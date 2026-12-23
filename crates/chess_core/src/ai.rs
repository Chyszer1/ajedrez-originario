use shakmaty::{
    Bitboard, CastlingMode, Chess, Color, File, KnownOutcome, Move, Outcome, Position, Rank, Role,
    Square, uci::UciMove,
};

use crate::bots::{BotEvalWeights, BotId, BotProfile, bot_profile};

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

    pub fn default_bot(self) -> BotId {
        match self {
            AiDifficulty::Basic => BotId::CentinelaCentro,
            AiDifficulty::Medium => BotId::ArquitectoDama,
        }
    }
}

const MATE_SCORE: i32 = 100_000;

/// Elige la mejor jugada usando el libro de aperturas y la evaluación estratégica del bot.
pub fn choose_best_move_for_bot(
    pos: &Chess,
    history_uci: &[String],
    bot_id: BotId,
) -> Option<Move> {
    let profile = bot_profile(bot_id);

    // 1. Consultar libro de aperturas estratégico si la secuencia coincide
    if let Some(book_mv) = match_opening_book(pos, history_uci, profile) {
        return Some(book_mv);
    }

    // 2. Búsqueda Minimax + poda alfa-beta + quiescence personalizada por perfil
    let mut moves: Vec<Move> = pos.legal_moves().into_iter().collect();
    if moves.is_empty() {
        return None;
    }

    order_moves(pos, &mut moves, profile.weights);

    let depth = profile.search.depth;
    let maximizing = pos.turn() == Color::White;

    let mut scored_moves: Vec<(Move, i32)> = Vec::with_capacity(moves.len());
    let mut best_move = moves[0];
    let mut best_score = if maximizing {
        i32::MIN + 1
    } else {
        i32::MAX - 1
    };
    let mut alpha = i32::MIN + 1;
    let mut beta = i32::MAX - 1;

    for mv in moves {
        let Ok(next) = pos.clone().play(mv) else {
            continue;
        };
        let score = alphabeta(
            &next,
            depth.saturating_sub(1),
            profile.search.quiescence_depth,
            alpha,
            beta,
            !maximizing,
            profile,
        );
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
        scored_moves.push((mv, score));
    }

    if scored_moves.is_empty() {
        return None;
    }

    if profile.search.noise_cp > 0 && best_score.abs() < MATE_SCORE - 1000 {
        let threshold = profile.search.noise_cp;
        let candidates: Vec<&Move> = scored_moves
            .iter()
            .filter(|(_, s)| (best_score - *s).abs() <= threshold)
            .map(|(m, _)| m)
            .collect();
        if !candidates.is_empty() {
            let idx = deterministic_mix(history_uci.len(), pos.board().occupied().count())
                % candidates.len();
            return Some(*candidates[idx]);
        }
    }

    Some(best_move)
}

/// Compatibilidad simple: delega a `choose_best_move_for_bot`.
pub fn choose_best_move(pos: &Chess, difficulty: AiDifficulty) -> Option<Move> {
    choose_best_move_for_bot(pos, &[], difficulty.default_bot())
}

fn match_opening_book(pos: &Chess, history_uci: &[String], profile: &BotProfile) -> Option<Move> {
    let mut matching_next: Vec<&str> = Vec::new();
    for &line in profile.opening_lines {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() > history_uci.len()
            && tokens[..history_uci.len()]
                .iter()
                .zip(history_uci.iter())
                .all(|(a, b)| a == b)
        {
            matching_next.push(tokens[history_uci.len()]);
        }
    }

    if matching_next.is_empty() {
        return None;
    }

    let pick = matching_next[deterministic_mix(history_uci.len(), profile.estimated_elo as usize)
        % matching_next.len()];
    let uci: UciMove = pick.parse().ok()?;
    uci.to_move(pos).ok()
}

fn deterministic_mix(a: usize, b: usize) -> usize {
    let mut x = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_add(13);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x as usize
}

fn alphabeta(
    pos: &Chess,
    depth: u8,
    q_depth: u8,
    mut alpha: i32,
    mut beta: i32,
    maximizing: bool,
    profile: &BotProfile,
) -> i32 {
    if let Outcome::Known(outcome) = pos.outcome() {
        return match outcome {
            KnownOutcome::Decisive { winner } => {
                let ply_bonus = i32::from(depth) * 15;
                match winner {
                    Color::White => MATE_SCORE + ply_bonus,
                    Color::Black => -(MATE_SCORE + ply_bonus),
                }
            }
            KnownOutcome::Draw => 0,
        };
    }

    if depth == 0 {
        return quiescence(pos, q_depth, alpha, beta, maximizing, profile);
    }

    let mut moves: Vec<Move> = pos.legal_moves().into_iter().collect();
    order_moves(pos, &mut moves, profile.weights);

    if maximizing {
        let mut value = i32::MIN + 1;
        for mv in moves {
            let Ok(next) = pos.clone().play(mv) else {
                continue;
            };
            value = value.max(alphabeta(
                &next,
                depth - 1,
                q_depth,
                alpha,
                beta,
                false,
                profile,
            ));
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
            value = value.min(alphabeta(
                &next,
                depth - 1,
                q_depth,
                alpha,
                beta,
                true,
                profile,
            ));
            beta = beta.min(value);
            if alpha >= beta {
                break;
            }
        }
        value
    }
}

fn quiescence(
    pos: &Chess,
    q_depth: u8,
    mut alpha: i32,
    mut beta: i32,
    maximizing: bool,
    profile: &BotProfile,
) -> i32 {
    if let Outcome::Known(outcome) = pos.outcome() {
        return match outcome {
            KnownOutcome::Decisive { winner } => match winner {
                Color::White => MATE_SCORE,
                Color::Black => -MATE_SCORE,
            },
            KnownOutcome::Draw => 0,
        };
    }

    let stand_pat = evaluate_position(pos, profile.weights);
    if q_depth == 0 {
        return stand_pat;
    }

    if maximizing {
        if stand_pat >= beta {
            return stand_pat;
        }
        alpha = alpha.max(stand_pat);

        let mut captures: Vec<Move> = pos
            .legal_moves()
            .into_iter()
            .filter(|m| m.is_capture() || m.is_promotion())
            .collect();
        order_moves(pos, &mut captures, profile.weights);

        let mut best = stand_pat;
        for mv in captures {
            let Ok(next) = pos.clone().play(mv) else {
                continue;
            };
            let score = quiescence(&next, q_depth - 1, alpha, beta, false, profile);
            best = best.max(score);
            alpha = alpha.max(best);
            if alpha >= beta {
                break;
            }
        }
        best
    } else {
        if stand_pat <= alpha {
            return stand_pat;
        }
        beta = beta.min(stand_pat);

        let mut captures: Vec<Move> = pos
            .legal_moves()
            .into_iter()
            .filter(|m| m.is_capture() || m.is_promotion())
            .collect();
        order_moves(pos, &mut captures, profile.weights);

        let mut best = stand_pat;
        for mv in captures {
            let Ok(next) = pos.clone().play(mv) else {
                continue;
            };
            let score = quiescence(&next, q_depth - 1, alpha, beta, true, profile);
            best = best.min(score);
            beta = beta.min(best);
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

fn order_moves(pos: &Chess, moves: &mut [Move], weights: BotEvalWeights) {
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
        if matches!(m, Move::Castle { .. }) {
            score += weights.king_safety * 15;
        }
        let to = m.to();
        let f = i32::from(to.file() as u8);
        let r = i32::from(to.rank() as u8);
        let center_dist = (2 * f - 7).abs() + (2 * r - 7).abs();
        score -= center_dist * (weights.center_control.max(4) / 4);
        -score
    });
}

fn evaluate_position(pos: &Chess, w: BotEvalWeights) -> i32 {
    let board = pos.board();
    let total_non_king_material: i32 = board
        .iter()
        .filter(|(_, p)| p.role != Role::King)
        .map(|(_, p)| role_value(p.role))
        .sum();
    let is_endgame = total_non_king_material <= 2600;

    let mut white_bishops = 0u8;
    let mut black_bishops = 0u8;
    let mut white_material = 0i32;
    let mut black_material = 0i32;
    let mut score = 0i32;

    let white_king_sq = board.king_of(Color::White);
    let black_king_sq = board.king_of(Color::Black);

    for (sq, piece) in board.iter() {
        let base_val = role_value(piece.role);
        let mut bonus = 0i32;

        let rank = match piece.color {
            Color::White => sq.rank() as i32,
            Color::Black => 7 - (sq.rank() as i32),
        };
        let file = sq.file() as i32;
        let mir_file = file.min(7 - file);

        match piece.role {
            Role::Pawn => {
                // Control central clásico
                if (file == 3 || file == 4) && (rank == 3 || rank == 4) {
                    bonus += w.center_control;
                } else if (file == 2 || file == 5) && rank == 3 {
                    bonus += w.center_control / 2;
                }
                // Avance general de peón
                bonus += rank * (if is_endgame { 12 } else { 4 });

                // Empuje lateral moderno (a4/h4/a5/h5)
                if (file == 0 || file == 7) && (3..=5).contains(&rank) {
                    bonus += w.flank_pawn_pushes;
                }

                // Peón pasado (sin peones rivales delante en su columna o adyacentes)
                if is_passed_pawn(board, sq, piece.color) {
                    bonus += (w.endgame_technique + 12) + rank * 6;
                }
            }
            Role::Knight => {
                bonus += mir_file * (w.center_control / 3 + 3) + rank.min(5) * 4;
                // Puesto avanzado (outpost) en filas 4-5
                if (4..=5).contains(&rank) && (2..=5).contains(&file) {
                    bonus += w.space_and_activity / 2;
                }
            }
            Role::Bishop => {
                match piece.color {
                    Color::White => white_bishops += 1,
                    Color::Black => black_bishops += 1,
                }
                bonus += mir_file * 5 + rank.min(4) * 3;
                // Fianchetto hipermoderno (g2/b2/g7/b7)
                let is_fianchetto = (file == 1 || file == 6) && rank == 1;
                if is_fianchetto {
                    bonus += w.fianchetto_and_bishops;
                }
            }
            Role::Rook => {
                if rank == 6 {
                    bonus += w.space_and_activity + 8;
                }
                // Columna semiabierta o abierta
                let file_mask = Bitboard::from_file(sq.file());
                let own_pawns = (board.pawns() & board.by_color(piece.color) & file_mask).count();
                if own_pawns == 0 {
                    bonus += w.pawn_structure / 2 + 8;
                }
            }
            Role::Queen => {
                bonus += mir_file * 3 + (w.space_and_activity / 4);
            }
            Role::King => {
                if is_endgame {
                    // Rey activo hacia el centro en finales
                    let center_bonus = (mir_file + rank.min(4)) * (w.endgame_technique / 3 + 4);
                    bonus += center_bonus;
                } else {
                    // Seguridad del rey en apertura / medio juego (enrocado en flanco)
                    if rank == 0 && (file <= 2 || file >= 6) {
                        bonus += w.king_safety;
                        // Escudo de peones frente al rey
                        let shield_rank = match piece.color {
                            Color::White => Rank::Second,
                            Color::Black => Rank::Seventh,
                        };
                        let shield_sq = Square::from_coords(sq.file(), shield_rank);
                        if board
                            .piece_at(shield_sq)
                            .is_some_and(|p| p.role == Role::Pawn && p.color == piece.color)
                        {
                            bonus += w.king_safety / 2;
                        }
                    } else if rank >= 2 {
                        bonus -= rank * (w.king_safety / 2 + 6);
                    }
                }
            }
        }

        // Proximidad agresiva de piezas mayores/menores al rey enemigo
        if piece.role != Role::King && piece.role != Role::Pawn {
            let enemy_king = match piece.color {
                Color::White => black_king_sq,
                Color::Black => white_king_sq,
            };
            if let Some(ek) = enemy_king {
                let dist = sq.distance(ek) as i32;
                if dist <= 3 {
                    bonus += (4 - dist) * (w.king_attack / 3);
                }
            }
        }

        match piece.color {
            Color::White => {
                white_material += base_val;
                score += base_val + bonus;
            }
            Color::Black => {
                black_material += base_val;
                score -= base_val + bonus;
            }
        }
    }

    // Pareja de alfiles
    if white_bishops >= 2 {
        score += w.fianchetto_and_bishops;
    }
    if black_bishops >= 2 {
        score -= w.fianchetto_and_bishops;
    }

    // Penalizar peones doblados según peso de estructura
    for f_idx in 0..8u32 {
        let mask = Bitboard::from_file(File::new(f_idx));
        let wp = (board.pawns() & board.white() & mask).count() as i32;
        let bp = (board.pawns() & board.black() & mask).count() as i32;
        if wp > 1 {
            score -= (wp - 1) * (w.pawn_structure / 2 + 4);
        }
        if bp > 1 {
            score += (bp - 1) * (w.pawn_structure / 2 + 4);
        }
    }

    // Simplificación técnica cuando un bando tiene ventaja clara de material
    let mat_diff = white_material - black_material;
    if mat_diff.abs() >= 200 {
        let simplification_bonus = (4000 - total_non_king_material.min(4000)) / 120;
        let scaled = simplification_bonus * (w.endgame_technique / 6).max(1);
        if mat_diff > 0 {
            score += scaled;
        } else {
            score -= scaled;
        }
    }

    // Movilidad/espacio del turno actual (ligero desempate dinámico)
    let mobility = pos.legal_moves().len() as i32;
    let mob_bonus = mobility * (w.space_and_activity / 10).max(1);
    if pos.turn() == Color::White {
        score += mob_bonus;
    } else {
        score -= mob_bonus;
    }

    score
}

fn is_passed_pawn(board: &shakmaty::Board, sq: Square, color: Color) -> bool {
    let enemy_pawns = board.pawns() & board.by_color(!color);
    let f = sq.file() as i32;
    let r = sq.rank() as i32;
    for df in -1..=1 {
        let nf = f + df;
        if !(0..8).contains(&nf) {
            continue;
        }
        let mut nr = r + match color {
            Color::White => 1,
            Color::Black => -1,
        };
        while (0..8).contains(&nr) {
            let check_sq = Square::from_coords(File::new(nf as u32), Rank::new(nr as u32));
            if enemy_pawns.contains(check_sq) {
                return false;
            }
            nr += match color {
                Color::White => 1,
                Color::Black => -1,
            };
        }
    }
    true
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

pub fn move_to_uci(mv: &Move) -> String {
    UciMove::from_move(*mv, CastlingMode::Standard).to_string()
}

/// Evaluación rápida de la posición desde el punto de vista de Blancas (+ favorable Blancas, - favorable Negras).
pub fn evaluate_position_cp(pos: &Chess, depth: u8) -> i32 {
    if let Outcome::Known(outcome) = pos.outcome() {
        return match outcome {
            KnownOutcome::Decisive { winner } => match winner {
                Color::White => MATE_SCORE,
                Color::Black => -MATE_SCORE,
            },
            KnownOutcome::Draw => 0,
        };
    }
    let profile = bot_profile(BotId::OraculoNeural);
    alphabeta(
        pos,
        depth,
        2,
        i32::MIN + 1,
        i32::MAX - 1,
        pos.turn() == Color::White,
        profile,
    )
}

/// Evalúa la mejor jugada desde `pos` y también el puntaje de una jugada específica `played_mv`
/// desde la perspectiva del bando que mueve (`+` favorable al que mueve, `-` desfavorable).
pub fn evaluate_move_comparison(pos: &Chess, played_mv: &Move, depth: u8) -> (Move, i32, i32) {
    let profile = bot_profile(BotId::OraculoNeural);
    let maximizing = pos.turn() == Color::White;
    let mut moves: Vec<Move> = pos.legal_moves().into_iter().collect();
    order_moves(pos, &mut moves, profile.weights);

    let mut best_move = *played_mv;
    let mut best_white_cp = if maximizing {
        i32::MIN + 1
    } else {
        i32::MAX - 1
    };
    let mut played_white_cp = 0i32;

    let q_depth = 3;
    let mut alpha = i32::MIN + 1;
    let mut beta = i32::MAX - 1;

    // Evaluar primero todas las jugadas legales con poda alfa-beta para hallar la mejor
    for mv in &moves {
        let Ok(next) = pos.clone().play(*mv) else {
            continue;
        };
        let score = alphabeta(
            &next,
            depth.saturating_sub(1),
            q_depth,
            alpha,
            beta,
            !maximizing,
            profile,
        );
        if maximizing {
            if score > best_white_cp {
                best_white_cp = score;
                best_move = *mv;
            }
            alpha = alpha.max(best_white_cp);
        } else {
            if score < best_white_cp {
                best_white_cp = score;
                best_move = *mv;
            }
            beta = beta.min(best_white_cp);
        }
    }

    // Si la jugada realizada es distinta a la mejor, calcular su puntaje exacto sin cortes de alpha/beta del mejor
    if &best_move == played_mv {
        played_white_cp = best_white_cp;
    } else if let Ok(after_played) = pos.clone().play(*played_mv) {
        played_white_cp = alphabeta(
            &after_played,
            depth.saturating_sub(1),
            q_depth,
            i32::MIN + 1,
            i32::MAX - 1,
            !maximizing,
            profile,
        );
    }

    let sign = if maximizing { 1 } else { -1 };
    (best_move, best_white_cp * sign, played_white_cp * sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::BOT_PROFILES;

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

    #[test]
    fn all_bots_produce_legal_opening_moves() {
        let pos = Chess::default();
        for profile in BOT_PROFILES {
            let mv = choose_best_move_for_bot(&pos, &[], profile.id);
            assert!(
                mv.is_some(),
                "Bot {} failed to choose opening move",
                profile.name
            );
        }
    }
}
