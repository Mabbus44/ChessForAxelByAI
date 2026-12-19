use axum::Router;
use axum::extract::{Json, Query, State};
use axum::http::header::COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Position};
use sqlx::{PgConnection, PgPool};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tower_http::services::{ServeDir, ServeFile};

use crate::chess::{self, MoveCoords, Winner};
use crate::database::{self, GameRow};

#[derive(Clone)]
struct AppState {
    db: PgPool,
    /// Latest game as of the last write. Writes hold this lock, so it is always in step with the DB.
    cache: Arc<Mutex<GameCache>>,
}

#[derive(Clone, Copy, Default)]
struct GameCache {
    game_id: i64,
    move_count: i32,
}

#[derive(Serialize)]
struct GameStateResponse {
    game_id: i64,
    move_count: i32,
    status: &'static str,
    axel_color: Option<&'static str>,
    winner: Option<String>,
    side_to_move: Option<&'static str>,
    board: [[Option<char>; 8]; 8],
    legal_moves: Vec<MoveCoords>,
    last_moved_to: Option<chess::Coord>,
    captured_by_axel: Vec<char>,
    captured_by_opponent: Vec<char>,
}

#[derive(Deserialize)]
struct StartGameRequest {
    axel_color: String,
}

enum AppError {
    Unauthorized,
    Forbidden,
    BadRequest(&'static str),
    Conflict(&'static str),
    Internal(anyhow::Error),
}

type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Wrong password".to_string()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "Only Axel can do that".to_string()),
            AppError::BadRequest(message) => (StatusCode::BAD_REQUEST, message.to_string()),
            AppError::Conflict(message) => (StatusCode::CONFLICT, message.to_string()),
            AppError::Internal(error) => {
                eprintln!("{error:?}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Server error".to_string())
            }
        };
        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(error: anyhow::Error) -> Self {
        AppError::Internal(error)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        AppError::Internal(error.into())
    }
}

pub async fn run() {
    let db = database::get_db().await;
    database::init_db(&db).await.expect("Failed to create chess tables");
    let cache = load_cache(&db).await.expect("Failed to load latest game");

    let app = Router::new()
        .route("/state", get(state))
        .route("/start_game", post(start_game))
        .route("/move", post(make_move))
        .route("/has_moved_on", get(has_moved_on))
        .route("/give_up", post(give_up))
        .with_state(AppState { db, cache: Arc::new(Mutex::new(cache)) })
        .fallback_service(
            ServeDir::new("../FE/dist").not_found_service(ServeFile::new("../FE/dist/index.html")),
        );

    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    println!("Listening on http://{address}");

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("Failed to bind server socket");
    axum::serve(listener, app).await.expect("Server failed");
}

async fn load_cache(db: &PgPool) -> anyhow::Result<GameCache> {
    let mut conn = db.acquire().await?;
    let Some(game) = database::latest_game(&mut conn).await? else {
        return Ok(GameCache::default());
    };
    let moves = database::game_moves(&mut conn, game.id).await?;
    Ok(GameCache { game_id: game.id, move_count: moves.len() as i32 })
}

#[derive(Deserialize)]
struct MovedOnQuery {
    game_id: i64,
    move_no: i32,
}

#[derive(Serialize)]
struct MovedOnResponse {
    moved_on: bool,
}

async fn has_moved_on(State(app): State<AppState>, headers: HeaderMap, Query(query): Query<MovedOnQuery>) -> AppResult<Json<MovedOnResponse>> {
    let mut conn = app.db.acquire().await?;
    authorize(&mut conn, &headers).await?;
    let cache = *app.cache.lock().await;
    Ok(Json(MovedOnResponse {
        moved_on: cache.game_id != query.game_id || cache.move_count != query.move_no,
    }))
}

async fn state(State(app): State<AppState>, headers: HeaderMap) -> AppResult<Json<GameStateResponse>> {
    let mut conn = app.db.acquire().await?;
    authorize(&mut conn, &headers).await?;
    Ok(Json(build_state(&mut conn).await?))
}

async fn start_game(
    State(app): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<StartGameRequest>,
) -> AppResult<Json<GameStateResponse>> {
    let mut cache = app.cache.lock().await;
    let mut tx = app.db.begin().await?;
    authorize(&mut tx, &headers).await?;
    if !is_axel(&headers) {
        return Err(AppError::Forbidden);
    }
    let axel_color = chess::parse_color(&request.axel_color)
        .ok_or(AppError::BadRequest("axel_color must be white or black"))?;
    if database::latest_game(&mut tx).await?.is_some_and(|game| game.playing) {
        return Err(AppError::Conflict("A game is already in progress"));
    }
    database::create_game(&mut tx, axel_color).await?;
    let state = build_state(&mut tx).await?;
    tx.commit().await?;
    *cache = GameCache { game_id: state.game_id, move_count: state.move_count };
    Ok(Json(state))
}

async fn make_move(
    State(app): State<AppState>,
    headers: HeaderMap,
    Json(coords): Json<MoveCoords>,
) -> AppResult<Json<GameStateResponse>> {
    let mut cache = app.cache.lock().await;
    let mut tx = app.db.begin().await?;
    authorize(&mut tx, &headers).await?;
    let game = playing_game_locked(&mut tx).await?;
    let moves = database::game_moves(&mut tx, game.id).await?;
    let mut position = chess::replay(&moves)?.position;
    let caller = caller_color(&headers, game.axel_color);
    let mv = chess::validate_move(&position, caller, coords).map_err(AppError::BadRequest)?;
    position.play_unchecked(mv);
    database::insert_move(&mut tx, game.id, moves.len() as i32 + 1, coords).await?;
    if let Some(winner) = chess::result_after(&position) {
        database::finish_game(&mut tx, game.id, winner).await?;
    }
    let state = build_state(&mut tx).await?;
    tx.commit().await?;
    *cache = GameCache { game_id: state.game_id, move_count: state.move_count };
    Ok(Json(state))
}

async fn give_up(State(app): State<AppState>, headers: HeaderMap) -> AppResult<Json<GameStateResponse>> {
    let mut cache = app.cache.lock().await;
    let mut tx = app.db.begin().await?;
    authorize(&mut tx, &headers).await?;
    let game = playing_game_locked(&mut tx).await?;
    let moves = database::game_moves(&mut tx, game.id).await?;
    let position = chess::replay(&moves)?.position;
    let caller = caller_color(&headers, game.axel_color);
    if position.turn() != caller {
        return Err(AppError::BadRequest("It is not your turn"));
    }
    database::insert_move(&mut tx, game.id, moves.len() as i32 + 1, MoveCoords::GIVE_UP).await?;
    database::finish_game(&mut tx, game.id, Winner::from_color(caller.other())).await?;
    let state = build_state(&mut tx).await?;
    tx.commit().await?;
    *cache = GameCache { game_id: state.game_id, move_count: state.move_count };
    Ok(Json(state))
}

async fn playing_game_locked(conn: &mut PgConnection) -> AppResult<GameRow> {
    database::latest_game_locked(conn)
        .await?
        .filter(|game| game.playing)
        .ok_or(AppError::BadRequest("No game in progress"))
}

async fn build_state(conn: &mut PgConnection) -> AppResult<GameStateResponse> {
    let Some(game) = database::latest_game(conn).await? else {
        return Ok(GameStateResponse {
            game_id: 0,
            move_count: 0,
            status: "none",
            axel_color: None,
            winner: None,
            side_to_move: None,
            board: chess::board(&Chess::default()),
            legal_moves: vec![],
            last_moved_to: None,
            captured_by_axel: vec![],
            captured_by_opponent: vec![],
        });
    };
    let moves = database::game_moves(conn, game.id).await?;
    let replay = chess::replay(&moves)?;

    let mut captured_by_axel = vec![];
    let mut captured_by_opponent = vec![];
    for &(captor, role) in &replay.captures {
        let piece = chess::piece_char(captor.other(), role);
        if captor == game.axel_color {
            captured_by_axel.push(piece);
        } else {
            captured_by_opponent.push(piece);
        }
    }

    let (status, side_to_move, legal_moves) = if game.playing {
        ("playing", Some(chess::color_name(replay.position.turn())), chess::legal_coords(&replay.position))
    } else {
        ("over", None, vec![])
    };
    Ok(GameStateResponse {
        game_id: game.id,
        move_count: moves.len() as i32,
        status,
        axel_color: Some(chess::color_name(game.axel_color)),
        winner: game.winner,
        side_to_move,
        board: chess::board(&replay.position),
        legal_moves,
        last_moved_to: chess::last_moved_to(&moves),
        captured_by_axel,
        captured_by_opponent,
    })
}

async fn authorize(conn: &mut PgConnection, headers: &HeaderMap) -> AppResult<()> {
    let given = cookie(headers, "chess_password");
    let stored = database::get_password(conn).await?;
    match (given, stored) {
        (Some(given), Some(stored)) if given == stored => Ok(()),
        _ => Err(AppError::Unauthorized),
    }
}

fn is_axel(headers: &HeaderMap) -> bool {
    cookie(headers, "chess_player").as_deref() == Some("axel")
}

fn caller_color(headers: &HeaderMap, axel_color: Color) -> Color {
    if is_axel(headers) {
        axel_color
    } else {
        axel_color.other()
    }
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then(|| value.to_string())
        })
}
