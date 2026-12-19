use std::collections::HashMap;
use shakmaty::{
    Chess, Color, File, KnownOutcome, Move, Outcome, Piece, Position, Role, Square,
    fen::Fen,
    san::San,
};

use crate::ai::move_to_uci;
use crate::bots::BotId;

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

    pub fn status(&self) -> GameStatus {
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
}
