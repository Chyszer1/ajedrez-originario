use crate::strategies::{HistoricalSchool, StrategicStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotId {
    WeichafeNovato,
    CentinelaCentro,
    GuardianLondres,
    ArquitectoDama,
    SombraHipermoderna,
    SabioFinal,
    MuroProfilactico,
    TormentaRiga,
    OraculoNeural,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DifficultyRating {
    MuyFacil,
    Aficionado,
    Intermedio,
    Avanzado,
    Maestro,
}

impl DifficultyRating {
    pub fn label(self) -> &'static str {
        match self {
            DifficultyRating::MuyFacil => "Muy Fácil",
            DifficultyRating::Aficionado => "Aficionado",
            DifficultyRating::Intermedio => "Intermedio",
            DifficultyRating::Avanzado => "Avanzado",
            DifficultyRating::Maestro => "Maestro",
        }
    }

    pub fn stars(self) -> &'static str {
        match self {
            DifficultyRating::MuyFacil => "★☆☆☆☆",
            DifficultyRating::Aficionado => "★★☆☆☆",
            DifficultyRating::Intermedio => "★★★☆☆",
            DifficultyRating::Avanzado => "★★★★☆",
            DifficultyRating::Maestro => "★★★★★",
        }
    }
}

/// Pesos de evaluación heurística que moldean la personalidad estratégica del bot.
#[derive(Debug, Clone, Copy)]
pub struct BotEvalWeights {
    /// Peso del centro (`e4/d4/e5/d5` y casillas centrales extendidas).
    pub center_control: i32,
    /// Peso de ataques hacia el área del rey rival (piezas y avances de flanco).
    pub king_attack: i32,
    /// Peso de resguardo del propio rey (enroque y escudo de peones).
    pub king_safety: i32,
    /// Peso de estructura de peones (penaliza peones doblados/aislados, premia cadenas).
    pub pawn_structure: i32,
    /// Bono por alfiles en fianchetto (`b2/g2/b7/g7`) y pareja de alfiles.
    pub fianchetto_and_bishops: i32,
    /// Bono por movilidad/actividad de piezas y espacio avanzado.
    pub space_and_activity: i32,
    /// Bono por empujes laterales modernos (`h4`/`a4`/`h5`/`a5`).
    pub flank_pawn_pushes: i32,
    /// Bono de simplificación cuando va ganando y rey activo en finales.
    pub endgame_technique: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct BotSearchConfig {
    pub depth: u8,
    pub quiescence_depth: u8,
    /// Ruido controlado en centipeones para simular errores humanos en niveles bajos.
    pub noise_cp: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct BotProfile {
    pub id: BotId,
    pub name: &'static str,
    pub rating: DifficultyRating,
    pub estimated_elo: u16,
    pub school: HistoricalSchool,
    pub style: StrategicStyle,
    pub strategy_ids: &'static [&'static str],
    pub summary: &'static str,
    pub weights: BotEvalWeights,
    pub search: BotSearchConfig,
    /// Líneas de apertura en formato UCI separadas por espacios (ej: `"e2e4 e7e5 g1f3 b8c6 f1c4"`).
    pub opening_lines: &'static [&'static str],
}

pub static BOT_PROFILES: &[BotProfile] = &[
    BotProfile {
        id: BotId::WeichafeNovato,
        name: "Weichafe Novato",
        rating: DifficultyRating::MuyFacil,
        estimated_elo: 650,
        school: HistoricalSchool::Romantic,
        style: StrategicStyle::AggressiveAttack,
        strategy_ids: &["italian_game", "kings_gambit", "fried_liver"],
        summary: "Sigue la escuela Romántica: busca aperturas abiertas, ataques tempranos a f7/f2 y capturas directas, con errores tácticos ocasionales.",
        weights: BotEvalWeights {
            center_control: 10,
            king_attack: 22,
            king_safety: 4,
            pawn_structure: 4,
            fianchetto_and_bishops: 6,
            space_and_activity: 8,
            flank_pawn_pushes: 4,
            endgame_technique: 4,
        },
        search: BotSearchConfig {
            depth: 1,
            quiescence_depth: 1,
            noise_cp: 95,
        },
        opening_lines: &[
            "e2e4 e7e5 g1f3 b8c6 f1c4 f8c5",
            "e2e4 e7e5 f2f4 e5f4 g1f3",
            "e2e4 c7c5 f1c4",
            "d2d4 d7d5 e2e4 d5e4",
        ],
    },
    BotProfile {
        id: BotId::CentinelaCentro,
        name: "Centinela del Centro",
        rating: DifficultyRating::Aficionado,
        estimated_elo: 900,
        school: HistoricalSchool::Classical,
        style: StrategicStyle::PositionalControl,
        strategy_ids: &["ruy_lopez", "scotch_game"],
        summary: "Aplica principios clásicos tempranos: ocupa el centro con e4/d4 y desarrolla caballos y alfiles hacia el corazón del tablero (Española y Escocesa).",
        weights: BotEvalWeights {
            center_control: 24,
            king_attack: 10,
            king_safety: 14,
            pawn_structure: 12,
            fianchetto_and_bishops: 8,
            space_and_activity: 10,
            flank_pawn_pushes: 0,
            endgame_technique: 8,
        },
        search: BotSearchConfig {
            depth: 2,
            quiescence_depth: 1,
            noise_cp: 42,
        },
        opening_lines: &[
            "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6",
            "e2e4 e7e5 g1f3 b8c6 d2d4 e5d4 f3d4",
            "d2d4 d7d5 g1f3 g8f6 e2e3",
        ],
    },
    BotProfile {
        id: BotId::GuardianLondres,
        name: "Guardián de Londres",
        rating: DifficultyRating::Aficionado,
        estimated_elo: 1100,
        school: HistoricalSchool::Modern,
        style: StrategicStyle::ProphylacticSolid,
        strategy_ids: &["london_system", "slav_defense"],
        summary: "Sistema Londres con blancas y Eslava con negras: arma una pirámide sólida de peones (d4-c3-e3) con alfil en f4/f5 y enroque seguro.",
        weights: BotEvalWeights {
            center_control: 16,
            king_attack: 8,
            king_safety: 24,
            pawn_structure: 20,
            fianchetto_and_bishops: 10,
            space_and_activity: 8,
            flank_pawn_pushes: 0,
            endgame_technique: 10,
        },
        search: BotSearchConfig {
            depth: 2,
            quiescence_depth: 2,
            noise_cp: 18,
        },
        opening_lines: &[
            "d2d4 d7d5 c1f4 g8f6 e2e3 e7e6 g1f3 f8d6",
            "d2d4 g8f6 c1f4 d7d5 e2e3 c7c5 c2c3",
            "e2e4 c7c6 d2d4 d7d5 b1c3 d5e4 c3e4 c8f5",
        ],
    },
    BotProfile {
        id: BotId::ArquitectoDama,
        name: "Arquitecto de la Dama",
        rating: DifficultyRating::Intermedio,
        estimated_elo: 1300,
        school: HistoricalSchool::Classical,
        style: StrategicStyle::PositionalControl,
        strategy_ids: &["queens_gambit", "minority_attack", "catalan_opening"],
        summary: "Posicional clásico (Gambito de Dama y Catalana): cuida la estructura de peones, evita debilidades y presiona el flanco de dama con ataque de minorías.",
        weights: BotEvalWeights {
            center_control: 22,
            king_attack: 10,
            king_safety: 18,
            pawn_structure: 26,
            fianchetto_and_bishops: 16,
            space_and_activity: 14,
            flank_pawn_pushes: 4,
            endgame_technique: 14,
        },
        search: BotSearchConfig {
            depth: 3,
            quiescence_depth: 2,
            noise_cp: 8,
        },
        opening_lines: &[
            "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 f8e7",
            "d2d4 d7d5 c2c4 c7c6 g1f3 g8f6 b1c3",
            "d2d4 g8f6 c2c4 e7e6 g2g3 d7d5 f1g2",
            "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7",
        ],
    },
    BotProfile {
        id: BotId::SombraHipermoderna,
        name: "Sombra Hipermoderna",
        rating: DifficultyRating::Intermedio,
        estimated_elo: 1420,
        school: HistoricalSchool::Hypermodern,
        style: StrategicStyle::HypermodernCounter,
        strategy_ids: &[
            "nimzo_indian",
            "kings_indian",
            "grunfeld",
            "reti_opening",
            "english_opening",
        ],
        summary: "Escuela Hipermoderna (Nimzowitsch / India de Rey / Réti): fianchetta alfiles en g2/g7/b2, cede espacio inicial y destruye el centro rival desde los costados.",
        weights: BotEvalWeights {
            center_control: 12,
            king_attack: 16,
            king_safety: 16,
            pawn_structure: 14,
            fianchetto_and_bishops: 28,
            space_and_activity: 20,
            flank_pawn_pushes: 8,
            endgame_technique: 12,
        },
        search: BotSearchConfig {
            depth: 3,
            quiescence_depth: 3,
            noise_cp: 4,
        },
        opening_lines: &[
            "g1f3 d7d5 c2c4 d5c4 g2g3 g8f6 f1g2",
            "c2c4 e7e5 b1c3 g8f6 g2g3 f8b4 f1g2",
            "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6",
            "d2d4 g8f6 c2c4 e7e6 b1c3 f8b4",
            "e2e4 g8f6 e4e5 f6d5",
        ],
    },
    BotProfile {
        id: BotId::SabioFinal,
        name: "Sabio del Final",
        rating: DifficultyRating::Avanzado,
        estimated_elo: 1550,
        school: HistoricalSchool::Classical,
        style: StrategicStyle::EndgameTechnique,
        strategy_ids: &["endgame_technique", "caro_kann", "berlin_defense"],
        summary: "Técnica de Capablanca y Muro de Berlín: juega defensas ultra sólidas (Caro-Kann / Berlín), simplifica cuando lleva ventaja y domina finales con rey activo.",
        weights: BotEvalWeights {
            center_control: 18,
            king_attack: 8,
            king_safety: 22,
            pawn_structure: 24,
            fianchetto_and_bishops: 14,
            space_and_activity: 14,
            flank_pawn_pushes: 2,
            endgame_technique: 30,
        },
        search: BotSearchConfig {
            depth: 3,
            quiescence_depth: 3,
            noise_cp: 0,
        },
        opening_lines: &[
            "e2e4 c7c6 d2d4 d7d5 b1c3 d5e4 c3e4 c8f5",
            "e2e4 e7e5 g1f3 b8c6 f1b5 g8f6 e1g1 f6e4",
            "d2d4 d7d5 c2c4 e7e6 g1f3 g8f6 g2g3",
        ],
    },
    BotProfile {
        id: BotId::MuroProfilactico,
        name: "Muro Profiláctico",
        rating: DifficultyRating::Avanzado,
        estimated_elo: 1680,
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::ProphylacticSolid,
        strategy_ids: &["prophylaxis", "overprotection_blockade", "french_defense"],
        summary: "Estilo Petrosian / Karpov: prioriza seguridad total, bloqueo de peones y profilaxis para ahogar las amenazas del rival antes de contraatacar.",
        weights: BotEvalWeights {
            center_control: 20,
            king_attack: 10,
            king_safety: 28,
            pawn_structure: 26,
            fianchetto_and_bishops: 14,
            space_and_activity: 18,
            flank_pawn_pushes: 4,
            endgame_technique: 18,
        },
        search: BotSearchConfig {
            depth: 4,
            quiescence_depth: 2,
            noise_cp: 0,
        },
        opening_lines: &[
            "e2e4 e7e6 d2d4 d7d5 b1c3 f8b4 e4e5 c7c5",
            "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 g1f3 f8e7",
            "c2c4 c7c5 g1f3 g8f6 b1c3 b8c6",
        ],
    },
    BotProfile {
        id: BotId::TormentaRiga,
        name: "Tormenta de Riga",
        rating: DifficultyRating::Avanzado,
        estimated_elo: 1750,
        school: HistoricalSchool::Soviet,
        style: StrategicStyle::AggressiveAttack,
        strategy_ids: &[
            "tal_sacrificial_attack",
            "sicilian_najdorf",
            "sicilian_dragon",
            "outposts_and_pawn_storm",
        ],
        summary: "Inspirado en Mikhail Tal: busca posiciones agudas (Siciliana Najdorf/Dragón), lanza tormentas de peones y prioriza la iniciativa sobre el rey enemigo.",
        weights: BotEvalWeights {
            center_control: 18,
            king_attack: 30,
            king_safety: 12,
            pawn_structure: 8,
            fianchetto_and_bishops: 16,
            space_and_activity: 24,
            flank_pawn_pushes: 18,
            endgame_technique: 10,
        },
        search: BotSearchConfig {
            depth: 4,
            quiescence_depth: 3,
            noise_cp: 0,
        },
        opening_lines: &[
            "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6",
            "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 g7g6",
            "e2e4 e7e5 g1f3 b8c6 f1c4 f8c5 c2c3 g8f6 d2d4",
            "d2d4 g8f6 c2c4 c7c5 d4d5 e7e6 b1c3 e6d5 c4d5 d7d6",
        ],
    },
    BotProfile {
        id: BotId::OraculoNeural,
        name: "Oráculo Neural",
        rating: DifficultyRating::Maestro,
        estimated_elo: 1950,
        school: HistoricalSchool::NeuralAi,
        style: StrategicStyle::DynamicSpaceAi,
        strategy_ids: &[
            "alphazero_flank_space",
            "jobava_london",
            "catalan_opening",
            "sicilian_najdorf",
        ],
        summary: "Era de redes neuronales (AlphaZero / Jobava / Stockfish NNUE): combina cálculo profundo con avances laterales h4/a4, alta movilidad y presión universal.",
        weights: BotEvalWeights {
            center_control: 22,
            king_attack: 22,
            king_safety: 22,
            pawn_structure: 18,
            fianchetto_and_bishops: 22,
            space_and_activity: 28,
            flank_pawn_pushes: 16,
            endgame_technique: 22,
        },
        search: BotSearchConfig {
            depth: 4,
            quiescence_depth: 4,
            noise_cp: 0,
        },
        opening_lines: &[
            "d2d4 d7d5 b1c3 g8f6 c1f4",
            "d2d4 g8f6 c2c4 e7e6 g1f3 d7d5 g2g3",
            "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 c1e3",
            "c2c4 e7e5 g2g3 g8f6 f1g2 d7d5 c4d5 f6d5",
        ],
    },
];

pub fn bot_profile(id: BotId) -> &'static BotProfile {
    BOT_PROFILES
        .iter()
        .find(|p| p.id == id)
        .expect("all BotId variants exist in BOT_PROFILES")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strategies::STRATEGY_CATALOG;
    use shakmaty::{Chess, Position, uci::UciMove};

    #[test]
    fn all_bot_opening_books_and_strategy_refs_are_valid() {
        for profile in BOT_PROFILES {
            for &sid in profile.strategy_ids {
                assert!(
                    STRATEGY_CATALOG.iter().any(|s| s.id == sid),
                    "Bot {} references unknown strategy id {}",
                    profile.name,
                    sid
                );
            }
            for &line in profile.opening_lines {
                let mut pos = Chess::default();
                for token in line.split_whitespace() {
                    let uci: UciMove = token
                        .parse()
                        .unwrap_or_else(|_| panic!("Invalid UCI '{token}' in {}", profile.name));
                    let mv = uci.to_move(&pos).unwrap_or_else(|_| {
                        panic!(
                            "Illegal move '{token}' in line '{line}' for {}",
                            profile.name
                        )
                    });
                    pos = pos.play(mv).unwrap();
                }
            }
        }
    }
}
