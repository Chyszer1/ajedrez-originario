use shakmaty::{Chess, Color, KnownOutcome, Move, Outcome, Position, Role, Square};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiDifficulty {
    Basic,
    Medium,
}

impl AiDifficulty {
    pub fn display_name(self) -> &'static str {
        match self {
            AiDifficulty::Basic => "Básico",
            AiDifficulty::Medium => "Medio",
        }
    }

    fn search_depth(self) -> u8 {
        match self {
            AiDifficulty::Basic => 2,
            AiDifficulty::Medium => 3,
        }
    }
}

const MATE_SCORE: i32 = 100_000;

/// Elige la mejor jugada legal para el turno actual usando Minimax + poda alfa-beta.
pub fn choose_best_move(pos: &Chess, difficulty: AiDifficulty) -> Option<Move> {
    let mut moves: Vec<Move> = pos.legal_moves().into_iter().collect();
    if moves.is_empty() {
        return None;
    }

    order_moves(pos, &mut moves);

    let depth = difficulty.search_depth();
    let maximizing = pos.turn() == Color::White;

    let mut best_move = moves[0].clone();
    let mut best_score = if maximizing { i32::MIN + 1 } else { i32::MAX - 1 };
    let mut alpha = i32::MIN + 1;
    let mut beta = i32::MAX - 1;

    for mv in moves {
        let Ok(next) = pos.clone().play(mv.clone()) else {
            continue;
        };
        let score = alphabeta(&next, depth - 1, alpha, beta, !maximizing);
        if maximizing {
            if score > best_score {
                best_score = score;
                best_move = mv;
            }
            alpha = alpha.max(best_score);
        } else {
            if score < best_score {
                best_score = score;
                best_move = mv;
            }
            beta = beta.min(best_score);
        }
    }

    Some(best_move)
}

fn alphabeta(pos: &Chess, depth: u8, mut alpha: i32, mut beta: i32, maximizing: bool) -> i32 {
    if let Outcome::Known(outcome) = pos.outcome() {
        return match outcome {
            KnownOutcome::Decisive { winner } => {
                let ply_bonus = i32::from(depth) * 10;
                match winner {
                    Color::White => MATE_SCORE + ply_bonus,
                    Color::Black => -(MATE_SCORE + ply_bonus),
                }
            }
            KnownOutcome::Draw => 0,
        };
    }

    if depth == 0 {
        return evaluate_position(pos);
    }

    let mut moves: Vec<Move> = pos.legal_moves().into_iter().collect();
    order_moves(pos, &mut moves);

    if maximizing {
        let mut value = i32::MIN + 1;
        for mv in moves {
            let Ok(next) = pos.clone().play(mv) else {
                continue;
            };
            value = value.max(alphabeta(&next, depth - 1, alpha, beta, false));
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        value
    } else {
        let mut value = i32::MAX - 1;
        for mv in moves {
            let Ok(next) = pos.clone().play(mv) else {
                continue;
            };
            value = value.min(alphabeta(&next, depth - 1, alpha, beta, true));
            beta = beta.min(value);
            if alpha >= beta {
                break;
            }
        }
        value
    }
}

fn order_moves(pos: &Chess, moves: &mut [Move]) {
    moves.sort_by_cached_key(|m| {
        let mut score = 0i32;
        if let Some(cap) = m.capture() {
            let attacker = m
                .from()
                .and_then(|sq| pos.board().piece_at(sq))
                .map(|p| role_value(p.role))
                .unwrap_or(100);
            score += 10_000 + role_value(cap) * 10 - attacker;
        }
        if let Some(promo) = m.promotion() {
            score += 5_000 + role_value(promo);
        }
        // Slight center preference
        let to = m.to();
        let f = i32::from(to.file() as u8);
        let r = i32::from(to.rank() as u8);
        let center_dist = (2 * f - 7).abs() + (2 * r - 7).abs();
        score -= center_dist;
        -score
    });
}

fn evaluate_position(pos: &Chess) -> i32 {
    let mut score = 0i32;
    for (sq, piece) in pos.board().iter() {
        let val = role_value(piece.role) + positional_bonus(piece.role, piece.color, sq);
        match piece.color {
            Color::White => score += val,
            Color::Black => score -= val,
        }
    }
    score
}

fn role_value(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 320,
        Role::Bishop => 330,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 20_000,
    }
}

fn positional_bonus(role: Role, color: Color, sq: Square) -> i32 {
    let rank = match color {
        Color::White => sq.rank() as usize,
        Color::Black => 7 - (sq.rank() as usize),
    };
    let file = sq.file() as usize;
    let mir_file = file.min(7 - file); // 0=edge, 3=center

    match role {
        Role::Pawn => {
            let center = if mir_file >= 2 { 10 } else { 0 };
            (rank as i32) * 6 + center
        }
        Role::Knight | Role::Bishop => ((mir_file as i32) * 8) + ((rank.min(5) as i32) * 4),
        Role::Rook => {
            let seventh = if rank == 6 { 18 } else { 0 };
            seventh + (mir_file as i32) * 2
        }
        Role::Queen => (mir_file as i32) * 3,
        Role::King => {
            if rank == 0 && mir_file <= 2 {
                12
            } else {
                -((rank as i32) * 4)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_finds_mate_in_one() {
        let mut game = crate::ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();

        let mv = choose_best_move(game.position(), AiDifficulty::Basic).expect("legal move");
        assert_eq!(mv.from(), Some(Square::D8));
        assert_eq!(mv.to(), Square::H4);
    }
}
