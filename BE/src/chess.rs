use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, File, Move, Position, Rank, Role, Square};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveCoords {
    pub from_x: i32,
    pub from_y: i32,
    pub to_x: i32,
    pub to_y: i32,
}

impl MoveCoords {
    pub const GIVE_UP: MoveCoords = MoveCoords { from_x: -1, from_y: -1, to_x: -1, to_y: -1 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winner {
    White,
    Black,
    Draw,
}

impl Winner {
    pub fn from_color(color: Color) -> Winner {
        match color {
            Color::White => Winner::White,
            Color::Black => Winner::Black,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Winner::White => "white",
            Winner::Black => "black",
            Winner::Draw => "draw",
        }
    }
}

pub fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
    }
}

pub fn parse_color(name: &str) -> Option<Color> {
    match name {
        "white" => Some(Color::White),
        "black" => Some(Color::Black),
        _ => None,
    }
}

pub struct Replay {
    pub position: Chess,
    /// Each entry is (colour that captured, role of the captured piece).
    pub captures: Vec<(Color, Role)>,
}

pub fn replay(moves: &[MoveCoords]) -> Result<Replay> {
    let mut position = Chess::default();
    let mut captures = Vec::new();
    for &coords in moves {
        if coords == MoveCoords::GIVE_UP {
            break;
        }
        let mv = find_move(&position, coords).ok_or_else(|| anyhow!("Stored move {coords:?} is not legal"))?;
        if let Some(role) = mv.capture() {
            captures.push((position.turn(), role));
        }
        position.play_unchecked(mv);
    }
    Ok(Replay { position, captures })
}

pub fn validate_move(position: &Chess, caller: Color, coords: MoveCoords) -> Result<Move, &'static str> {
    if position.turn() != caller {
        return Err("It is not your turn");
    }
    find_move(position, coords).ok_or("Illegal move")
}

pub fn legal_coords(position: &Chess) -> Vec<MoveCoords> {
    position
        .legal_moves()
        .iter()
        .filter(|mv| promotes_to_queen_or_none(**mv))
        .filter_map(|&mv| {
            let (from_x, from_y) = to_xy(mv.from()?);
            let (to_x, to_y) = to_xy(client_to(mv));
            Some(MoveCoords { from_x, from_y, to_x, to_y })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Coord {
    pub x: i32,
    pub y: i32,
}

/// Give-up rows carry no square, so the latest real move is used even if a give-up came after it.
pub fn last_moved_to(moves: &[MoveCoords]) -> Option<Coord> {
    moves
        .iter()
        .rev()
        .find(|mv| **mv != MoveCoords::GIVE_UP)
        .map(|mv| Coord { x: mv.to_x, y: mv.to_y })
}

pub fn board(position: &Chess) -> [[Option<char>; 8]; 8] {
    let mut rows = [[None; 8]; 8];
    for (y, row) in rows.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let square = Square::from_coords(File::new(x as u32), Rank::new(y as u32));
            *cell = position.board().piece_at(square).map(|piece| piece_char(piece.color, piece.role));
        }
    }
    rows
}

pub fn piece_char(color: Color, role: Role) -> char {
    let letter = match role {
        Role::Pawn => 'p',
        Role::Knight => 'n',
        Role::Bishop => 'b',
        Role::Rook => 'r',
        Role::Queen => 'q',
        Role::King => 'k',
    };
    match color {
        Color::White => letter.to_ascii_uppercase(),
        Color::Black => letter,
    }
}

/// `None` while the game goes on. Stalemate and kings-only positions are draws; checkmate is a win for the side that just moved.
pub fn result_after(position: &Chess) -> Option<Winner> {
    if position.board().occupied().count() == 2 {
        return Some(Winner::Draw);
    }
    if !position.legal_moves().is_empty() {
        return None;
    }
    Some(if position.is_check() {
        Winner::from_color(position.turn().other())
    } else {
        Winner::Draw
    })
}

fn find_move(position: &Chess, coords: MoveCoords) -> Option<Move> {
    let from = square(coords.from_x, coords.from_y)?;
    let to = square(coords.to_x, coords.to_y)?;
    position
        .legal_moves()
        .iter()
        .copied()
        .find(|&mv| mv.from() == Some(from) && client_to(mv) == to && promotes_to_queen_or_none(mv))
}

fn square(x: i32, y: i32) -> Option<Square> {
    if !(0..8).contains(&x) || !(0..8).contains(&y) {
        return None;
    }
    Some(Square::from_coords(File::new(x as u32), Rank::new(y as u32)))
}

fn to_xy(square: Square) -> (i32, i32) {
    (square.file().to_usize() as i32, square.rank().to_usize() as i32)
}

/// The client sends the king's destination for castling, not the rook square that shakmaty reports.
fn client_to(mv: Move) -> Square {
    match mv {
        Move::Castle { king, rook } => Square::from_coords(if king < rook { File::G } else { File::C }, king.rank()),
        _ => mv.to(),
    }
}

/// Promotion is always to queen, so only the queen variant of a promoting move is offered.
fn promotes_to_queen_or_none(mv: Move) -> bool {
    mv.promotion().is_none_or(|role| role == Role::Queen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::{CastlingMode, fen::Fen};

    fn mc(from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> MoveCoords {
        MoveCoords { from_x, from_y, to_x, to_y }
    }

    fn position_from_fen(fen: &str) -> Chess {
        Fen::from_ascii(fen.as_bytes()).unwrap().into_position(CastlingMode::Standard).unwrap()
    }

    #[test]
    fn accepts_legal_move_for_side_to_move() {
        assert!(validate_move(&Chess::default(), Color::White, mc(4, 1, 4, 3)).is_ok());
    }

    #[test]
    fn rejects_move_by_player_not_to_move() {
        assert_eq!(validate_move(&Chess::default(), Color::Black, mc(4, 6, 4, 4)), Err("It is not your turn"));
    }

    #[test]
    fn rejects_illegal_move() {
        assert_eq!(validate_move(&Chess::default(), Color::White, mc(4, 1, 4, 4)), Err("Illegal move"));
    }

    #[test]
    fn promotion_is_queen() {
        let position = position_from_fen("8/P6k/8/8/8/8/8/K7 w - - 0 1");
        let mv = validate_move(&position, Color::White, mc(0, 6, 0, 7)).unwrap();
        assert_eq!(mv.promotion(), Some(Role::Queen));
    }

    #[test]
    fn castling_is_addressed_by_king_destination() {
        let position = position_from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
        let mv = validate_move(&position, Color::White, mc(4, 0, 6, 0)).unwrap();
        assert!(mv.is_castle());
    }

    #[test]
    fn checkmate_gives_win_to_side_that_moved() {
        // f3 e5 g4 Qh4#
        let moves = [mc(5, 1, 5, 2), mc(4, 6, 4, 4), mc(6, 1, 6, 3), mc(3, 7, 7, 3)];
        let replayed = replay(&moves).unwrap();
        assert_eq!(result_after(&replayed.position), Some(Winner::Black));
    }

    #[test]
    fn last_moved_to_skips_give_up_row() {
        let moves = [mc(4, 1, 4, 3), mc(4, 6, 4, 4), MoveCoords::GIVE_UP];
        assert_eq!(last_moved_to(&moves), Some(Coord { x: 4, y: 4 }));
        assert_eq!(last_moved_to(&[]), None);
    }

    #[test]
    fn stalemate_is_a_draw() {
        let position = position_from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(result_after(&position), Some(Winner::Draw));
    }

    #[test]
    fn only_kings_left_is_a_draw_even_when_a_king_can_move() {
        let position = position_from_fen("8/8/8/4k3/8/8/8/4K3 w - - 0 1");
        assert!(!position.legal_moves().is_empty());
        assert_eq!(result_after(&position), Some(Winner::Draw));
    }

    #[test]
    fn game_goes_on_while_a_non_king_piece_remains() {
        let position = position_from_fen("8/8/8/4k3/8/8/8/4KR2 w - - 0 1");
        assert_eq!(result_after(&position), None);
    }
}
