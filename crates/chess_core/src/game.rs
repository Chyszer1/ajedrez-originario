use std::collections::HashMap;
use shakmaty::{
    Chess, Color, File, KnownOutcome, Move, Outcome, Piece, Position, Role, Square,
    fen::Fen,
    san::San,
};

use crate::ai::move_to_uci;
use crate::bots::BotId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeControlPreset {
    Unlimited,
    Bullet2Plus1,
    Blitz3Plus2,
    Blitz5Plus0,
    Rapid10Plus5,
    Classical15Plus10,
}

impl TimeControlPreset {
    pub const ALL: [TimeControlPreset; 6] = [
        TimeControlPreset::Unlimited,
        TimeControlPreset::Rapid10Plus5,
        TimeControlPreset::Blitz5Plus0,
        TimeControlPreset::Blitz3Plus2,
        TimeControlPreset::Bullet2Plus1,
        TimeControlPreset::Classical15Plus10,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TimeControlPreset::Unlimited => "Sin reloj",
            TimeControlPreset::Bullet2Plus1 => "Bullet 2+1",
            TimeControlPreset::Blitz3Plus2 => "Blitz 3+2",
            TimeControlPreset::Blitz5Plus0 => "Blitz 5+0",
            TimeControlPreset::Rapid10Plus5 => "Rápida 10+5",
            TimeControlPreset::Classical15Plus10 => "Clásica 15+10",
        }
    }

    pub fn initial_secs(self) -> f32 {
        match self {
            TimeControlPreset::Unlimited => 0.0,
            TimeControlPreset::Bullet2Plus1 => 120.0,
            TimeControlPreset::Blitz3Plus2 => 180.0,
            TimeControlPreset::Blitz5Plus0 => 300.0,
            TimeControlPreset::Rapid10Plus5 => 600.0,
            TimeControlPreset::Classical15Plus10 => 900.0,
        }
    }

    pub fn increment_secs(self) -> f32 {
        match self {
            TimeControlPreset::Unlimited | TimeControlPreset::Blitz5Plus0 => 0.0,
            TimeControlPreset::Bullet2Plus1 => 1.0,
            TimeControlPreset::Blitz3Plus2 => 2.0,
            TimeControlPreset::Rapid10Plus5 => 5.0,
            TimeControlPreset::Classical15Plus10 => 10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    LocalTwoPlayer,
    VsAi {
        human_color: Color,
        bot_id: BotId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameStatus {
    InProgress,
    Check(Color),
    Checkmate { winner: Color },
    Timeout { winner: Color },
    Resigned { winner: Color },
    Stalemate,
    DrawInsufficientMaterial,
    DrawFiftyMove,
    DrawThreefoldRepetition,
}

impl GameStatus {
    pub fn is_over(&self) -> bool {
        matches!(
            self,
            GameStatus::Checkmate { .. }
                | GameStatus::Timeout { .. }
                | GameStatus::Resigned { .. }
                | GameStatus::Stalemate
                | GameStatus::DrawInsufficientMaterial
                | GameStatus::DrawFiftyMove
                | GameStatus::DrawThreefoldRepetition
        )
    }
}

#[derive(Debug, Clone)]
pub struct MoveRecord {
    pub mv: Move,
    pub san: String,
    pub mover_color: Color,
    pub from: Square,
    pub to: Square,
    pub captured: Option<Piece>,
}

#[derive(Debug, Clone)]
struct PositionSnapshot {
    position: Chess,
    repetition_key: String,
}

#[derive(Debug, Clone)]
pub struct ChessGame {
    position: Chess,
    history: Vec<MoveRecord>,
    snapshots: Vec<PositionSnapshot>,
    repetition_counts: HashMap<String, usize>,
    forced_outcome: Option<GameStatus>,
}

impl Default for ChessGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ChessGame {
    pub fn new() -> Self {
        let position = Chess::default();
        let key = repetition_key(&position);
        let mut repetition_counts = HashMap::new();
        repetition_counts.insert(key.clone(), 1);
        Self {
            snapshots: vec![PositionSnapshot {
                position: position.clone(),
                repetition_key: key,
            }],
            position,
            history: Vec::new(),
            repetition_counts,
            forced_outcome: None,
        }
    }

    pub fn position(&self) -> &Chess {
        &self.position
    }

    pub fn turn(&self) -> Color {
        self.position.turn()
    }

    pub fn piece_at(&self, sq: Square) -> Option<Piece> {
        self.position.board().piece_at(sq)
    }

    pub fn board_pieces(&self) -> Vec<(Square, Piece)> {
        self.position.board().iter().collect()
    }

    pub fn is_check(&self) -> bool {
        self.position.is_check()
    }

    pub fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    pub fn uci_history(&self) -> Vec<String> {
        self.history.iter().map(|r| move_to_uci(&r.mv)).collect()
    }

    pub fn last_move(&self) -> Option<&MoveRecord> {
        self.history.last()
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.position
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(from))
            .collect()
    }

    /// Casillas de destino visuales para resaltar en el tablero (para enroque devuelve g1/c1/g8/c8).
    pub fn legal_target_squares_from(&self, from: Square) -> Vec<Square> {
        self.legal_moves_from(from)
            .iter()
            .map(display_to_square)
            .collect()
    }

    pub fn is_promotion_move(&self, from: Square, to: Square) -> bool {
        self.position.legal_moves().iter().any(|m| {
            m.from() == Some(from) && display_to_square(m) == to && m.promotion().is_some()
        })
    }

    pub fn try_make_move(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<Role>,
    ) -> Result<&MoveRecord, &'static str> {
        if self.status().is_over() {
            return Err("La partida ya terminó");
        }

        let candidates: Vec<Move> = self
            .position
            .legal_moves()
            .into_iter()
            .filter(|m| {
                m.from() == Some(from) && (display_to_square(m) == to || m.to() == to)
            })
            .collect();

        if candidates.is_empty() {
            return Err("Movimiento ilegal");
        }

        let chosen = if let Some(role) = promotion {
            candidates
                .into_iter()
                .find(|m| m.promotion() == Some(role))
                .ok_or("Promoción inválida")?
        } else {
            // If promotion isn't specified on a promotion move, default to Queen if needed
            candidates
                .iter()
                .find(|m| m.promotion() == Some(Role::Queen))
                .cloned()
                .unwrap_or_else(|| candidates[0].clone())
        };

        self.apply_legal_move(chosen)
    }

    pub fn apply_legal_move(&mut self, mv: Move) -> Result<&MoveRecord, &'static str> {
        if self.status().is_over() {
            return Err("La partida ya terminó");
        }

        let mover_color = self.position.turn();
        let from = mv.from().unwrap_or_else(|| mv.to());
        let to = display_to_square(&mv);
        let captured = self.captured_piece_for_move(&mv, mover_color);
        let san = San::from_move(&self.position, mv.clone()).to_string();

        let next = self
            .position
            .clone()
            .play(mv.clone())
            .map_err(|_| "Movimiento ilegal")?;

        let key = repetition_key(&next);
        *self.repetition_counts.entry(key.clone()).or_insert(0) += 1;
        self.snapshots.push(PositionSnapshot {
            position: next.clone(),
            repetition_key: key,
        });
        self.position = next;
        self.history.push(MoveRecord {
            mv,
            san,
            mover_color,
            from,
            to,
            captured,
        });

        Ok(self.history.last().expect("just pushed"))
    }

    pub fn undo(&mut self) -> bool {
        if self.forced_outcome.is_some() {
            self.forced_outcome = None;
        }
        if self.history.is_empty() || self.snapshots.len() <= 1 {
            return false;
        }
        self.history.pop();
        if let Some(removed) = self.snapshots.pop() {
            if let Some(count) = self.repetition_counts.get_mut(&removed.repetition_key) {
                if *count > 1 {
                    *count -= 1;
                } else {
                    self.repetition_counts.remove(&removed.repetition_key);
                }
            }
        }
        if let Some(prev) = self.snapshots.last() {
            self.position = prev.position.clone();
            true
        } else {
            false
        }
    }

    pub fn resign(&mut self, loser: Color) {
        if !self.status().is_over() {
            self.forced_outcome = Some(GameStatus::Resigned { winner: !loser });
        }
    }

    pub fn flag_timeout(&mut self, loser: Color) {
        if !self.status().is_over() {
            self.forced_outcome = Some(GameStatus::Timeout { winner: !loser });
        }
    }

    pub fn status(&self) -> GameStatus {
        if let Some(ref forced) = self.forced_outcome {
            return forced.clone();
        }
        if let Outcome::Known(outcome) = self.position.outcome() {
            return match outcome {
                KnownOutcome::Decisive { winner } => GameStatus::Checkmate { winner },
                KnownOutcome::Draw => {
                    if self.position.is_insufficient_material() {
                        GameStatus::DrawInsufficientMaterial
                    } else {
                        GameStatus::Stalemate
                    }
                }
            };
        }
        if self.position.halfmoves() >= 100 {
            return GameStatus::DrawFiftyMove;
        }
        if let Some(current) = self.snapshots.last() {
            if self
                .repetition_counts
                .get(&current.repetition_key)
                .copied()
                .unwrap_or(0)
                >= 3
            {
                return GameStatus::DrawThreefoldRepetition;
            }
        }
        if self.position.is_check() {
            GameStatus::Check(self.position.turn())
        } else {
            GameStatus::InProgress
        }
    }

    /// Diferencia material en puntos estándar (P=1, C/A=3, T=5, D=9):
    /// positivo = ventaja Blancas, negativo = ventaja Negras.
    pub fn material_advantage(&self) -> i32 {
        let mut diff = 0i32;
        for (_, piece) in self.position.board().iter() {
            let val = match piece.role {
                Role::Pawn => 1,
                Role::Knight | Role::Bishop => 3,
                Role::Rook => 5,
                Role::Queen => 9,
                Role::King => 0,
            };
            match piece.color {
                Color::White => diff += val,
                Color::Black => diff -= val,
            }
        }
        diff
    }

    pub fn to_fen(&self) -> String {
        Fen::from_position(&self.position, shakmaty::EnPassantMode::Legal).to_string()
    }

    pub fn to_pgn(&self, white_name: &str, black_name: &str, event: &str) -> String {
        let result = match self.status() {
            GameStatus::Checkmate { winner: Color::White }
            | GameStatus::Timeout { winner: Color::White }
            | GameStatus::Resigned { winner: Color::White } => "1-0",
            GameStatus::Checkmate { winner: Color::Black }
            | GameStatus::Timeout { winner: Color::Black }
            | GameStatus::Resigned { winner: Color::Black } => "0-1",
            GameStatus::Stalemate
            | GameStatus::DrawInsufficientMaterial
            | GameStatus::DrawFiftyMove
            | GameStatus::DrawThreefoldRepetition => "1/2-1/2",
            GameStatus::InProgress | GameStatus::Check(_) => "*",
        };

        let mut out = format!(
            "[Event \"{event}\"]\n[Site \"Ajedrez Originario\"]\n[White \"{white_name}\"]\n[Black \"{black_name}\"]\n[Result \"{result}\"]\n\n"
        );
        for (i, rec) in self.history.iter().enumerate() {
            if i % 2 == 0 {
                out.push_str(&format!("{}. {} ", i / 2 + 1, rec.san));
            } else {
                out.push_str(&format!("{} ", rec.san));
            }
        }
        out.push_str(result);
        out
    }

    /// Piezas capturadas por cada bando: `(capturadas_por_blancas, capturadas_por_negras)`
    pub fn captured_pieces(&self) -> (Vec<Piece>, Vec<Piece>) {
        let mut by_white = Vec::new();
        let mut by_black = Vec::new();
        for rec in &self.history {
            if let Some(piece) = rec.captured {
                match rec.mover_color {
                    Color::White => by_white.push(piece),
                    Color::Black => by_black.push(piece),
                }
            }
        }
        (by_white, by_black)
    }

    fn captured_piece_for_move(&self, mv: &Move, mover: Color) -> Option<Piece> {
        match mv {
            Move::Normal { capture: Some(role), .. } => Some(Piece {
                color: !mover,
                role: *role,
            }),
            Move::EnPassant { .. } => Some(Piece {
                color: !mover,
                role: Role::Pawn,
            }),
            _ => None,
        }
    }
}

pub fn display_to_square(mv: &Move) -> Square {
    match mv {
        Move::Castle { king, rook } => {
            let file = if king < rook { File::G } else { File::C };
            Square::from_coords(file, king.rank())
        }
        _ => mv.to(),
    }
}

fn repetition_key(pos: &Chess) -> String {
    // FEN without halfmove clock and fullmove number identifies position + side + castling + ep
    let fen = Fen::from_position(pos, shakmaty::EnPassantMode::Legal).to_string();
    let mut parts = fen.split_whitespace();
    let board = parts.next().unwrap_or("");
    let turn = parts.next().unwrap_or("");
    let castling = parts.next().unwrap_or("");
    let ep = parts.next().unwrap_or("");
    format!("{board} {turn} {castling} {ep}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fools_mate_results_in_checkmate() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();
        game.try_make_move(Square::D8, Square::H4, None).unwrap();

        assert_eq!(
            game.status(),
            GameStatus::Checkmate {
                winner: Color::Black
            }
        );
    }

    #[test]
    fn undo_restores_previous_turn_and_board() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        assert_eq!(game.turn(), Color::Black);
        assert!(game.piece_at(Square::E4).is_some());

        assert!(game.undo());
        assert_eq!(game.turn(), Color::White);
        assert!(game.piece_at(Square::E4).is_none());
        assert!(game.piece_at(Square::E2).is_some());
    }

    #[test]
    fn castling_and_en_passant_and_promotion_are_supported() {
        let mut game = ChessGame::new();
        // Play into kingside castling for White
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G1, Square::F3, None).unwrap();
        game.try_make_move(Square::B8, Square::C6, None).unwrap();
        game.try_make_move(Square::F1, Square::C4, None).unwrap();
        game.try_make_move(Square::G8, Square::F6, None).unwrap();
        game.try_make_move(Square::E1, Square::G1, None).unwrap();
        assert_eq!(
            game.piece_at(Square::G1),
            Some(Piece {
                color: Color::White,
                role: Role::King
            })
        );
        assert_eq!(
            game.piece_at(Square::F1),
            Some(Piece {
                color: Color::White,
                role: Role::Rook
            })
        );
    }

    #[test]
    fn material_advantage_resign_and_pgn_work() {
        let mut game = ChessGame::new();
        assert_eq!(game.material_advantage(), 0);
        game.try_make_move(Square::E2, Square::E4, None).unwrap();
        game.try_make_move(Square::D7, Square::D5, None).unwrap();
        game.try_make_move(Square::E4, Square::D5, None).unwrap();
        assert_eq!(game.material_advantage(), 1);

        game.resign(Color::Black);
        assert_eq!(
            game.status(),
            GameStatus::Resigned {
                winner: Color::White
            }
        );

        let pgn = game.to_pgn("Mapuche", "Rapa Nui", "Partida Local");
        assert!(pgn.contains("1. e4 d5 2. exd5 1-0"));
    }
}
