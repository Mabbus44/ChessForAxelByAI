use anyhow::{Result, anyhow};
use shakmaty::Color;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgConnection, PgPool};

use crate::chess::{self, MoveCoords, Winner};

pub struct GameRow {
    pub id: i64,
    pub playing: bool,
    pub axel_color: Color,
    pub winner: Option<String>,
}

const LATEST_GAME_SQL: &str = "SELECT id, status, axel_color, winner FROM chess_games ORDER BY id DESC LIMIT 1";

pub async fn get_db() -> PgPool {
    let connection_string = std::env::var("DATABASE_CONNECTION_STRING").expect("DATABASE_CONNECTION_STRING is not set");
    PgPoolOptions::new()
        .max_connections(5)
        .connect(&connection_string)
        .await
        .expect("Failed to connect to database")
}

pub async fn init_db(db: &PgPool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS chess_settings (
            id INT PRIMARY KEY,
            password TEXT NOT NULL
        )
        "#,
    )
    .execute(db)
    .await?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS chess_games (
            id BIGSERIAL PRIMARY KEY,
            status TEXT NOT NULL CHECK (status IN ('playing', 'over')),
            axel_color TEXT NOT NULL CHECK (axel_color IN ('white', 'black')),
            winner TEXT CHECK (winner IN ('white', 'black', 'draw'))
        )
        "#,
    )
    .execute(db)
    .await?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS chess_moves (
            game_id BIGINT NOT NULL REFERENCES chess_games(id) ON DELETE CASCADE,
            move_no INT NOT NULL,
            move_from_x INT NOT NULL,
            move_from_y INT NOT NULL,
            move_to_x INT NOT NULL,
            move_to_y INT NOT NULL,
            PRIMARY KEY (game_id, move_no)
        )
        "#,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn get_password(conn: &mut PgConnection) -> Result<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT password FROM chess_settings WHERE id = 1")
        .fetch_optional(conn)
        .await?;
    Ok(row.map(|(password,)| password))
}

pub async fn latest_game(conn: &mut PgConnection) -> Result<Option<GameRow>> {
    load_latest_game(conn, LATEST_GAME_SQL).await
}

/// Locks the latest game row so that concurrent moves on the same game are serialised.
pub async fn latest_game_locked(conn: &mut PgConnection) -> Result<Option<GameRow>> {
    load_latest_game(conn, &format!("{LATEST_GAME_SQL} FOR UPDATE")).await
}

async fn load_latest_game(conn: &mut PgConnection, sql: &str) -> Result<Option<GameRow>> {
    let row: Option<(i64, String, String, Option<String>)> = sqlx::query_as(sql).fetch_optional(conn).await?;
    row.map(|(id, status, axel_color, winner)| {
        Ok(GameRow {
            id,
            playing: status == "playing",
            axel_color: chess::parse_color(&axel_color).ok_or_else(|| anyhow!("Invalid axel_color {axel_color}"))?,
            winner,
        })
    })
    .transpose()
}

pub async fn game_moves(conn: &mut PgConnection, game_id: i64) -> Result<Vec<MoveCoords>> {
    let rows: Vec<(i32, i32, i32, i32)> = sqlx::query_as(
        "SELECT move_from_x, move_from_y, move_to_x, move_to_y FROM chess_moves WHERE game_id = $1 ORDER BY move_no",
    )
    .bind(game_id)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(from_x, from_y, to_x, to_y)| MoveCoords { from_x, from_y, to_x, to_y })
        .collect())
}

pub async fn create_game(conn: &mut PgConnection, axel_color: Color) -> Result<()> {
    sqlx::query("INSERT INTO chess_games (status, axel_color) VALUES ('playing', $1)")
        .bind(chess::color_name(axel_color))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn insert_move(conn: &mut PgConnection, game_id: i64, move_no: i32, mv: MoveCoords) -> Result<()> {
    sqlx::query(
        "INSERT INTO chess_moves (game_id, move_no, move_from_x, move_from_y, move_to_x, move_to_y) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(game_id)
    .bind(move_no)
    .bind(mv.from_x)
    .bind(mv.from_y)
    .bind(mv.to_x)
    .bind(mv.to_y)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn finish_game(conn: &mut PgConnection, game_id: i64, winner: Winner) -> Result<()> {
    sqlx::query("UPDATE chess_games SET status = 'over', winner = $2 WHERE id = $1")
        .bind(game_id)
        .bind(winner.as_str())
        .execute(conn)
        .await?;
    Ok(())
}
