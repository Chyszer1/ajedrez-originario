use shakmaty::{Chess, Color, Move, Position, Role, Square, san::SanPlus};

use crate::ai::evaluate_move_comparison;
use crate::game::{MoveRecord, display_to_square};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveQuality {
    Excelente,
    Buena,
    Imprecision,
    Error,
    ErrorGrave,
}

impl MoveQuality {
    pub fn label(self) -> &'static str {
        match self {
            MoveQuality::Excelente => "Excelente",
            MoveQuality::Buena => "Buena",
            MoveQuality::Imprecision => "Imprecisión",
            MoveQuality::Error => "Error",
            MoveQuality::ErrorGrave => "Error grave",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            MoveQuality::Excelente => "!!",
            MoveQuality::Buena => "✓",
            MoveQuality::Imprecision => "?!",
            MoveQuality::Error => "?",
            MoveQuality::ErrorGrave => "??",
        }
    }

    pub fn rgb(self) -> [f32; 3] {
        match self {
            MoveQuality::Excelente => [0.22, 0.78, 0.48],
            MoveQuality::Buena => [0.46, 0.78, 0.34],
            MoveQuality::Imprecision => [0.92, 0.76, 0.25],
            MoveQuality::Error => [0.92, 0.50, 0.20],
            MoveQuality::ErrorGrave => [0.88, 0.24, 0.24],
        }
    }
}

#[derive(Debug, Clone)]
pub struct MoveAnalysis {
    pub ply_index: usize,
    pub move_number: usize,
    pub mover: Color,
    pub played_san: String,
    pub played_from: Square,
    pub played_to: Square,
    pub eval_best_cp: i32,
    pub eval_after_cp: i32,
    pub cp_loss: i32,
    pub quality: MoveQuality,
    /// Presente únicamente si la jugada NO fue `Excelente`.
    pub best_move_san: Option<String>,
    pub best_move_from: Option<Square>,
    pub best_move_to: Option<Square>,
    /// Hechos verificados por el motor (usados también para guiar sin alucinaciones a la IA local).
    pub facts: Vec<String>,
    /// Explicación actual mostrada en pantalla (determinista por defecto; enriquecible por IA local).
    pub explanation: String,
    /// Qué analizador generó `explanation` (ej. `"Motor Interno Rust"` u `"Ollama (qwen2.5:7b)"`).
    pub analyzer_used: String,
    pub fen_after: String,
}

#[derive(Debug, Clone, Default)]
pub struct QualityCounts {
    pub excelente: usize,
    pub buena: usize,
    pub imprecision: usize,
    pub error: usize,
    pub error_grave: usize,
}

impl QualityCounts {
    fn record(&mut self, q: MoveQuality) {
        match q {
            MoveQuality::Excelente => self.excelente += 1,
            MoveQuality::Buena => self.buena += 1,
            MoveQuality::Imprecision => self.imprecision += 1,
            MoveQuality::Error => self.error += 1,
            MoveQuality::ErrorGrave => self.error_grave += 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameReviewReport {
    pub moves: Vec<MoveAnalysis>,
    pub white_accuracy: f32,
    pub black_accuracy: f32,
    pub white_counts: QualityCounts,
    pub black_counts: QualityCounts,
}

/// Analiza toda la partida jugada por jugada usando el motor interno en Rust.
pub fn analyze_game_history(history: &[MoveRecord]) -> GameReviewReport {
    analyze_game_history_from_fen(
        &shakmaty::fen::Fen::from_position(&Chess::default(), shakmaty::EnPassantMode::Legal)
            .to_string(),
        history,
    )
}

/// Analiza una partida que comenzó desde cualquier posición inicial FEN válida.
pub fn analyze_game_history_from_fen(
    initial_fen: &str,
    history: &[MoveRecord],
) -> GameReviewReport {
    let mut pos = initial_fen
        .parse::<shakmaty::fen::Fen>()
        .ok()
        .and_then(|f| f.into_position(shakmaty::CastlingMode::Standard).ok())
        .unwrap_or_default();
    let mut analyses = Vec::with_capacity(history.len());
    let mut white_counts = QualityCounts::default();
    let mut black_counts = QualityCounts::default();
    let mut white_cpl_sum = 0f32;
    let mut white_n = 0usize;
    let mut black_cpl_sum = 0f32;
    let mut black_n = 0usize;

    for (ply_idx, rec) in history.iter().enumerate() {
        let analysis = analyze_single_move(&pos, rec, ply_idx);
        match rec.mover_color {
            Color::White => {
                white_counts.record(analysis.quality);
                white_cpl_sum += analysis.cp_loss.min(600) as f32;
                white_n += 1;
            }
            Color::Black => {
                black_counts.record(analysis.quality);
                black_cpl_sum += analysis.cp_loss.min(600) as f32;
                black_n += 1;
            }
        }
        analyses.push(analysis);
        if let Ok(next) = pos.clone().play(rec.mv) {
            pos = next;
        }
    }

    let accuracy = |sum: f32, n: usize| -> f32 {
        if n == 0 {
            100.0
        } else {
            let avg = sum / (n as f32);
            (100.0 * (-0.0042 * avg).exp()).clamp(5.0, 100.0)
        }
    };

    GameReviewReport {
        moves: analyses,
        white_accuracy: accuracy(white_cpl_sum, white_n),
        black_accuracy: accuracy(black_cpl_sum, black_n),
        white_counts,
        black_counts,
    }
}

pub fn analyze_single_move(pos_before: &Chess, rec: &MoveRecord, ply_index: usize) -> MoveAnalysis {
    let legal_count = pos_before.legal_moves().len();
    let depth = if legal_count <= 12 { 4 } else { 3 };
    let (best_mv, eval_best_cp, eval_after_cp) =
        evaluate_move_comparison(pos_before, &rec.mv, depth);

    let cp_loss = (eval_best_cp - eval_after_cp).max(0);
    let pos_after = pos_before
        .clone()
        .play(rec.mv)
        .unwrap_or_else(|_| pos_before.clone());

    let quality =
        if pos_after.is_checkmate() || legal_count <= 1 || best_mv == rec.mv || cp_loss <= 20 {
            MoveQuality::Excelente
        } else if eval_after_cp <= -90_000 && eval_best_cp > -90_000 {
            MoveQuality::ErrorGrave
        } else if cp_loss <= 60 {
            MoveQuality::Buena
        } else if cp_loss <= 130 {
            MoveQuality::Imprecision
        } else if cp_loss <= 280 {
            MoveQuality::Error
        } else {
            MoveQuality::ErrorGrave
        };

    let facts = collect_tactical_facts(
        pos_before,
        &pos_after,
        &rec.mv,
        &best_mv,
        quality,
        eval_best_cp,
        eval_after_cp,
        cp_loss,
    );

    let (best_move_san, best_move_from, best_move_to, explanation) =
        if quality == MoveQuality::Excelente {
            (
                None,
                None,
                None,
                build_excellent_explanation(&rec.san, &facts),
            )
        } else {
            let best_san = SanPlus::from_move(pos_before.clone(), best_mv).to_string();
            let best_from = best_mv.from().unwrap_or_else(|| best_mv.to());
            let best_to = display_to_square(&best_mv);
            let expl = build_non_excellent_explanation(&rec.san, quality, &best_san, &facts);
            (Some(best_san), Some(best_from), Some(best_to), expl)
        };

    let fen_after =
        shakmaty::fen::Fen::from_position(&pos_after, shakmaty::EnPassantMode::Legal).to_string();

    MoveAnalysis {
        ply_index,
        move_number: (ply_index / 2) + 1,
        mover: rec.mover_color,
        played_san: rec.san.clone(),
        played_from: rec.from,
        played_to: rec.to,
        eval_best_cp,
        eval_after_cp,
        cp_loss,
        quality,
        best_move_san,
        best_move_from,
        best_move_to,
        facts,
        explanation,
        analyzer_used: "Motor Interno Rust".to_string(),
        fen_after,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_tactical_facts(
    pos_before: &Chess,
    pos_after: &Chess,
    played_mv: &Move,
    best_mv: &Move,
    quality: MoveQuality,
    eval_best_cp: i32,
    eval_after_cp: i32,
    cp_loss: i32,
) -> Vec<String> {
    let mut facts = Vec::new();
    let mover = pos_before.turn();

    if pos_after.is_checkmate() {
        facts.push("Da jaque mate directo y gana la partida.".to_string());
        return facts;
    }
    if pos_after.is_check() {
        facts.push("Da jaque al rey rival, forzando respuesta.".to_string());
    }
    if matches!(played_mv, Move::Castle { .. }) {
        facts.push("Enroca para resguardar al rey y conectar las torres.".to_string());
    }
    if let Some(cap) = played_mv.capture() {
        facts.push(format!("Captura {}.", role_name_es(cap)));
    }
    if let Some(promo) = played_mv.promotion() {
        facts.push(format!("Corona el peón a {}.", role_name_es(promo)));
    }

    // Detectar si dejó una pieza propia valiosa atacada y sin defensa suficiente tras mover
    let board_after = pos_after.board();
    let mut hanging_pieces = Vec::new();
    for (sq, piece) in board_after.iter() {
        if piece.color == mover && piece.role != Role::King && piece.role != Role::Pawn {
            let attackers = board_after.attacks_to(sq, !mover, board_after.occupied());
            if !attackers.is_empty() {
                let defenders = board_after.attacks_to(sq, mover, board_after.occupied());
                let lowest_attacker_val = attackers
                    .into_iter()
                    .filter_map(|asq| board_after.piece_at(asq))
                    .map(|p| approx_cp(p.role))
                    .min()
                    .unwrap_or(999);
                if defenders.is_empty() || lowest_attacker_val < approx_cp(piece.role) {
                    hanging_pieces.push(format!("{} en {}", role_name_es(piece.role), sq));
                }
            }
        }
    }
    if !hanging_pieces.is_empty() && quality != MoveQuality::Excelente {
        facts.push(format!(
            "Deja vulnerable o atacado: {}.",
            hanging_pieces.join(", ")
        ));
    }

    if eval_after_cp <= -90_000 && eval_best_cp > -90_000 {
        facts.push("Permite una red de jaque mate forzado del rival.".to_string());
    }

    // Desarrollo / control central en apertura o medio juego
    let to_sq = display_to_square(played_mv);
    if matches!(
        to_sq,
        Square::E4 | Square::D4 | Square::E5 | Square::D5 | Square::C4 | Square::F4
    ) && quality == MoveQuality::Excelente
    {
        facts.push("Disputa activamente el centro del tablero.".to_string());
    }
    if let Some(from_sq) = played_mv.from()
        && let Some(p) = pos_before.board().piece_at(from_sq)
        && matches!(p.role, Role::Knight | Role::Bishop)
        && matches!(
            from_sq.rank(),
            shakmaty::Rank::First | shakmaty::Rank::Eighth
        )
        && !matches!(to_sq.rank(), shakmaty::Rank::First | shakmaty::Rank::Eighth)
    {
        facts.push(format!(
            "Desarrolla {} hacia una casilla activa.",
            role_name_es(p.role)
        ));
    }

    // Qué lograba la mejor alternativa si no fue Excelente
    if quality != MoveQuality::Excelente {
        let best_san = SanPlus::from_move(pos_before.clone(), *best_mv).to_string();
        if let Ok(pos_best) = pos_before.clone().play(*best_mv) {
            if pos_best.is_checkmate() {
                facts.push(format!(
                    "La alternativa {} daba jaque mate inmediato.",
                    best_san
                ));
            } else if let Some(cap) = best_mv.capture() {
                facts.push(format!(
                    "{} capturaba {} con mejor balance táctico.",
                    best_san,
                    role_name_es(cap)
                ));
            } else if pos_best.is_check() {
                facts.push(format!("{} generaba jaque e iniciativa.", best_san));
            } else if matches!(best_mv, Move::Castle { .. }) {
                facts.push(format!(
                    "{} aseguraba primero el rey con enroque.",
                    best_san
                ));
            } else {
                facts.push(format!(
                    "{} mantenía mejor coordinación y ahorro de {:.1} peones.",
                    best_san,
                    (cp_loss as f32) / 100.0
                ));
            }
        }
    }

    if facts.is_empty() {
        if quality == MoveQuality::Excelente {
            facts.push(
                "Mantiene la máxima precisión posicional y coordinación de piezas.".to_string(),
            );
        } else {
            facts.push(format!(
                "Cede aproximadamente {:.1} peones de valoración frente a la línea óptima.",
                (cp_loss as f32) / 100.0
            ));
        }
    }

    facts
}

fn build_excellent_explanation(san: &str, facts: &[String]) -> String {
    format!("{} es una jugada excelente: {}", san, facts.join(" "))
}

fn build_non_excellent_explanation(
    san: &str,
    quality: MoveQuality,
    best_san: &str,
    facts: &[String],
) -> String {
    let prefix = match quality {
        MoveQuality::Excelente => unreachable!(),
        MoveQuality::Buena => format!("{} es una jugada sólida y jugable.", san),
        MoveQuality::Imprecision => format!("{} es una imprecisión leve.", san),
        MoveQuality::Error => format!("{} es un error que cede ventaja.", san),
        MoveQuality::ErrorGrave => format!("{} es un error grave que compromete la posición.", san),
    };
    format!(
        "{} {} Mejor alternativa: {}.",
        prefix,
        facts.join(" "),
        best_san
    )
}

fn role_name_es(role: Role) -> &'static str {
    match role {
        Role::Pawn => "un peón",
        Role::Knight => "un caballo",
        Role::Bishop => "un alfil",
        Role::Rook => "una torre",
        Role::Queen => "la dama",
        Role::King => "el rey",
    }
}

fn approx_cp(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 320,
        Role::Bishop => 330,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 20_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChessGame;

    #[test]
    fn fools_mate_analysis_flags_blunder_and_excellent_mate() {
        let mut game = ChessGame::new();
        game.try_make_move(Square::F2, Square::F3, None).unwrap();
        game.try_make_move(Square::E7, Square::E5, None).unwrap();
        game.try_make_move(Square::G2, Square::G4, None).unwrap();
        game.try_make_move(Square::D8, Square::H4, None).unwrap();

        let report = analyze_game_history(game.history());
        assert_eq!(report.moves.len(), 4);

        // 2. g4?? permite mate en 1 -> debe ser ErrorGrave y sugerir alternativa
        let g4 = &report.moves[2];
        assert!(
            matches!(g4.quality, MoveQuality::ErrorGrave | MoveQuality::Error),
            "expected g4 to be flagged as error, got {:?}",
            g4.quality
        );
        assert!(g4.best_move_san.is_some());

        // 2... Dh4# es jaque mate -> Excelente y SIN sugerencia alternativa
        let qh4 = &report.moves[3];
        assert_eq!(qh4.quality, MoveQuality::Excelente);
        assert!(qh4.best_move_san.is_none());
    }
}
