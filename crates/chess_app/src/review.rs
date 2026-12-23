use std::collections::HashMap;

use bevy::prelude::*;
use bevy::tasks::futures_lite::future::{block_on, poll_once};
use bevy::tasks::{AsyncComputeTaskPool, Task};
use bevy::window::{MonitorSelection, WindowMode};
use chess_core::{
    Color as ChessColor, GameReviewReport, MoveQuality, analyze_game_history_from_fen,
};

use crate::local_ai::{
    AnalyzerKind, LocalAiRegistry, detect_local_ai_snapshot, explain_move_with_local_ai,
    spawn_ollama_serve,
};
use crate::sound::{ChessSoundEvent, sound_for_move};
use crate::state::{AppState, BoardMetrics, ReviewSession};
use crate::theme::ui_font;

pub struct ReviewPlugin;

impl Plugin for ReviewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ReviewExplainCache>()
            .add_systems(
                OnEnter(AppState::Review),
                (
                    setup_review_screen,
                    spawn_game_analysis_task,
                    trigger_ai_rescan_on_enter,
                ),
            )
            .add_systems(OnExit(AppState::Review), cleanup_review_resources)
            .add_systems(Update, poll_startup_ai_probe)
            .add_systems(
                Update,
                (
                    poll_game_analysis_task,
                    tick_ollama_boot_rescan,
                    trigger_and_poll_move_explain,
                    handle_review_keyboard,
                    sync_review_overview,
                    sync_review_move_card,
                )
                    .chain()
                    .run_if(in_state(AppState::Review)),
            );
    }
}

#[derive(Resource, Default)]
pub struct PendingStartupAiProbe(pub Option<Task<LocalAiRegistry>>);

#[derive(Resource)]
struct PendingGameAnalysis(Task<GameReviewReport>);

#[derive(Resource)]
struct PendingMoveExplain {
    ply: usize,
    analyzer_key: String,
    task: Task<Result<(String, String), String>>,
}

#[derive(Resource, Default)]
struct ReviewExplainCache {
    /// Clave: (ply_index, analyzer_key) -> (explicacion, etiqueta_analizador)
    entries: HashMap<(usize, String), (String, String)>,
    ollama_boot_timer: Option<f32>,
}

#[derive(Component)]
struct ReviewSidebar;

#[derive(Component)]
struct ReviewAccuracyText;

#[derive(Component)]
struct ReviewCountsText;

#[derive(Component)]
struct ReviewAnalyzerValueText;

#[derive(Component)]
struct ReviewAnalyzerStatusText;

#[derive(Component)]
struct ReviewStartOllamaBtn;

#[derive(Component)]
struct ReviewReexplainBtn;

#[derive(Component)]
struct ReviewPlyStatusText;

#[derive(Component)]
struct ReviewQualityBadgeBox;

#[derive(Component)]
struct ReviewQualityBadgeText;

#[derive(Component)]
struct ReviewMoveTitleText;

#[derive(Component)]
struct ReviewEvalText;

#[derive(Component)]
struct ReviewExplanationText;

#[derive(Component)]
struct ReviewAlternativeBox;

#[derive(Component)]
struct ReviewAlternativeText;

#[derive(Component)]
struct ReviewMoveListText;

#[derive(Component, Clone, Copy)]
enum ReviewAction {
    FirstMove,
    PrevMove,
    NextMove,
    LastMove,
    PrevAnalyzer,
    NextAnalyzer,
    RescanAi,
    StartOllama,
    ReexplainMove,
    ToggleFullscreen,
    BackToMenu,
}

fn analyzer_cache_key(kind: &AnalyzerKind) -> String {
    match kind {
        AnalyzerKind::Auto | AnalyzerKind::InternalRust => "Motor Interno Rust".to_string(),
        AnalyzerKind::Ollama(m) => format!("Ollama:{m}"),
        AnalyzerKind::LmStudio(m) => format!("LmStudio:{m}"),
    }
}

pub fn poll_startup_ai_probe(
    mut commands: Commands,
    probe: Option<ResMut<PendingStartupAiProbe>>,
    mut registry: ResMut<LocalAiRegistry>,
    review: Option<ResMut<ReviewSession>>,
) {
    let Some(mut probe_res) = probe else {
        return;
    };
    let Some(ref mut task) = probe_res.0 else {
        return;
    };
    if let Some(snapshot) = block_on(poll_once(task)) {
        let prev_selected = registry.selected.clone();
        *registry = snapshot;
        registry.selected = prev_selected;
        registry.scanning = false;
        probe_res.0 = None;
        commands.remove_resource::<PendingStartupAiProbe>();
        if let Some(mut rev) = review {
            rev.ui_dirty = true;
        }
    }
}

fn trigger_ai_rescan(commands: &mut Commands, registry: &mut LocalAiRegistry) {
    if registry.scanning {
        return;
    }
    registry.scanning = true;
    let task = AsyncComputeTaskPool::get().spawn(async move { detect_local_ai_snapshot() });
    commands.insert_resource(PendingStartupAiProbe(Some(task)));
}

fn trigger_ai_rescan_on_enter(mut commands: Commands, mut registry: ResMut<LocalAiRegistry>) {
    trigger_ai_rescan(&mut commands, &mut registry);
}

fn cleanup_review_resources(mut commands: Commands, mut cache: ResMut<ReviewExplainCache>) {
    commands.remove_resource::<PendingGameAnalysis>();
    commands.remove_resource::<PendingMoveExplain>();
    cache.entries.clear();
    cache.ollama_boot_timer = None;
}

fn spawn_game_analysis_task(
    mut commands: Commands,
    mut review: ResMut<ReviewSession>,
    mut cache: ResMut<ReviewExplainCache>,
) {
    cache.entries.clear();
    cache.ollama_boot_timer = None;
    review.report = None;
    review.ai_pending_ply = None;
    review.last_ai_error = None;
    review.ui_dirty = true;
    review.board_dirty = true;

    let initial_fen = review.initial_fen.clone();
    let history = review.history.clone();
    let task = AsyncComputeTaskPool::get()
        .spawn(async move { analyze_game_history_from_fen(&initial_fen, &history) });
    commands.insert_resource(PendingGameAnalysis(task));
}

fn poll_game_analysis_task(
    mut commands: Commands,
    pending: Option<ResMut<PendingGameAnalysis>>,
    mut review: ResMut<ReviewSession>,
    mut cache: ResMut<ReviewExplainCache>,
) {
    let Some(mut pending) = pending else {
        return;
    };
    if let Some(report) = block_on(poll_once(&mut pending.0)) {
        for mv in &report.moves {
            cache.entries.insert(
                (mv.ply_index, "Motor Interno Rust".to_string()),
                (mv.explanation.clone(), mv.analyzer_used.clone()),
            );
        }
        review.report = Some(report);
        review.ui_dirty = true;
        review.board_dirty = true;
        commands.remove_resource::<PendingGameAnalysis>();
    }
}

fn tick_ollama_boot_rescan(
    time: Res<Time>,
    mut commands: Commands,
    mut cache: ResMut<ReviewExplainCache>,
    mut registry: ResMut<LocalAiRegistry>,
    mut review: ResMut<ReviewSession>,
) {
    if let Some(ref mut timer) = cache.ollama_boot_timer {
        *timer -= time.delta_secs();
        if *timer <= 0.0 {
            cache.ollama_boot_timer = None;
            trigger_ai_rescan(&mut commands, &mut registry);
            review.ui_dirty = true;
        }
    }
}

fn trigger_and_poll_move_explain(
    mut commands: Commands,
    pending: Option<ResMut<PendingMoveExplain>>,
    mut review: ResMut<ReviewSession>,
    registry: Res<LocalAiRegistry>,
    mut cache: ResMut<ReviewExplainCache>,
) {
    // 1. Revisar si terminó una explicación asíncrona en vuelo
    if let Some(mut p) = pending {
        if let Some(res) = block_on(poll_once(&mut p.task)) {
            let ply = p.ply;
            let key = p.analyzer_key.clone();
            match res {
                Ok((expl, used)) => {
                    cache
                        .entries
                        .insert((ply, key), (expl.clone(), used.clone()));
                    if let Some(ref mut report) = review.report
                        && let Some(mv) = report.moves.get_mut(ply)
                    {
                        mv.explanation = expl;
                        mv.analyzer_used = used;
                    }
                    review.last_ai_error = None;
                }
                Err(err) => {
                    review.last_ai_error = Some(err);
                }
            }
            review.ai_pending_ply = None;
            review.ui_dirty = true;
            commands.remove_resource::<PendingMoveExplain>();
            return;
        }
        return;
    }

    // 2. Si el reporte ya existe, asegurar que la jugada actual muestre el analizador activo
    let current_ply = review.current_ply;
    let has_err = review.last_ai_error.is_some();
    let active = registry.resolve_active();
    let target_key = analyzer_cache_key(&active);

    let (ply, fact_to_explain, cache_updated) = {
        let Some(ref mut report) = review.report else {
            return;
        };
        if report.moves.is_empty() {
            return;
        }
        let ply = current_ply.min(report.moves.len() - 1);

        if let Some((cached_expl, cached_used)) =
            cache.entries.get(&(ply, target_key.clone())).cloned()
        {
            let mv = &mut report.moves[ply];
            let changed = mv.analyzer_used != cached_used || mv.explanation != cached_expl;
            if changed {
                mv.explanation = cached_expl;
                mv.analyzer_used = cached_used;
            }
            (ply, None, changed)
        } else {
            let need_ai =
                matches!(active, AnalyzerKind::Ollama(_) | AnalyzerKind::LmStudio(_)) && !has_err;
            let fact = if need_ai {
                Some(report.moves[ply].clone())
            } else {
                None
            };
            (ply, fact, false)
        }
    };

    if cache_updated {
        review.ui_dirty = true;
        return;
    }

    if let Some(fact) = fact_to_explain {
        let task = AsyncComputeTaskPool::get()
            .spawn(async move { explain_move_with_local_ai(&active, &fact) });
        review.ai_pending_ply = Some(ply);
        review.ui_dirty = true;
        commands.insert_resource(PendingMoveExplain {
            ply,
            analyzer_key: target_key,
            task,
        });
    }
}

fn review_sound_for_ply(review: &ReviewSession, ply: usize) -> Option<ChessSoundEvent> {
    let rec = review.history.get(ply)?;
    let status = if rec.san.ends_with('#') {
        chess_core::GameStatus::Checkmate {
            winner: rec.mover_color,
        }
    } else if rec.san.ends_with('+') {
        chess_core::GameStatus::Check(!rec.mover_color)
    } else {
        chess_core::GameStatus::InProgress
    };
    Some(sound_for_move(&rec.san, rec.captured.is_some(), &status))
}

fn handle_review_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut review: ResMut<ReviewSession>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let total = review.history.len();
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(AppState::Menu);
        return;
    }
    if total == 0 {
        return;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) && review.current_ply > 0 {
        review.current_ply -= 1;
        review.last_ai_error = None;
        review.animate_ply = true;
        review.board_dirty = true;
        review.ui_dirty = true;
        if let Some(ev) = review_sound_for_ply(&review, review.current_ply) {
            sound_writer.write(ev);
        }
    } else if keys.just_pressed(KeyCode::ArrowRight) && review.current_ply + 1 < total {
        review.current_ply += 1;
        review.last_ai_error = None;
        review.animate_ply = true;
        review.board_dirty = true;
        review.ui_dirty = true;
        if let Some(ev) = review_sound_for_ply(&review, review.current_ply) {
            sound_writer.write(ev);
        }
    } else if keys.just_pressed(KeyCode::Home) {
        review.current_ply = 0;
        review.last_ai_error = None;
        review.animate_ply = false;
        review.board_dirty = true;
        review.ui_dirty = true;
    } else if keys.just_pressed(KeyCode::End) {
        review.current_ply = total - 1;
        review.last_ai_error = None;
        review.animate_ply = false;
        review.board_dirty = true;
        review.ui_dirty = true;
    }
}

fn setup_review_screen(
    mut commands: Commands,
    metrics: Res<BoardMetrics>,
    registry: Res<LocalAiRegistry>,
) {
    let sidebar_w = metrics.sidebar_width.max(360.0);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16.0),
                top: px(16.0),
                bottom: px(16.0),
                width: px(sidebar_w),
                flex_direction: FlexDirection::Column,
                row_gap: px(8.0),
                padding: UiRect::all(px(14.0)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(12.0)),
                overflow: Overflow::clip_y(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.13, 0.10, 0.085)),
            BorderColor::all(Color::srgb(0.55, 0.41, 0.25)),
            ReviewSidebar,
            DespawnOnExit(AppState::Review),
        ))
        .with_children(|panel| {
            // Título
            panel.spawn((
                Text::new("REVISIÓN Y ANÁLISIS"),
                ui_font(20.0),
                TextColor(Color::srgb(0.96, 0.87, 0.70)),
            ));

            // Resumen de precisión y conteos
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(4.0),
                        padding: UiRect::all(px(9.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.17, 0.13, 0.11)),
                    BorderColor::all(Color::srgb(0.40, 0.30, 0.20)),
                ))
                .with_children(|summary| {
                    summary.spawn((
                        Text::new("Analizando partida..."),
                        ui_font(13.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.76)),
                        ReviewAccuracyText,
                    ));
                    summary.spawn((
                        Text::new(""),
                        ui_font(11.5),
                        TextColor(Color::srgb(0.79, 0.72, 0.62)),
                        ReviewCountsText,
                    ));
                });

            // Selector de Analizador / IA Local
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6.0),
                        padding: UiRect::all(px(9.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.13, 0.11)),
                    BorderColor::all(Color::srgb(0.42, 0.33, 0.22)),
                ))
                .with_children(|ai_box| {
                    ai_box.spawn((
                        Text::new("Analizador / IA Local"),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.88, 0.78, 0.60)),
                    ));
                    ai_box
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: px(6.0),
                            ..default()
                        })
                        .with_children(|row| {
                            spawn_mini_btn(row, ReviewAction::PrevAnalyzer, "<");
                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(6.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                                BorderColor::all(Color::srgb(0.35, 0.27, 0.19)),
                            ))
                            .with_child((
                                Text::new(registry.selected.label()),
                                ui_font(12.5),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                                ReviewAnalyzerValueText,
                            ));
                            spawn_mini_btn(row, ReviewAction::NextAnalyzer, ">");
                        });

                    ai_box.spawn((
                        Text::new(registry.status_summary()),
                        ui_font(11.5),
                        TextColor(Color::srgb(0.75, 0.72, 0.65)),
                        ReviewAnalyzerStatusText,
                    ));

                    ai_box
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(6.0),
                            ..default()
                        })
                        .with_children(|actions_row| {
                            spawn_action_chip(actions_row, ReviewAction::RescanAi, "Detectar IA");
                            actions_row
                                .spawn((
                                    Node {
                                        flex_grow: 1.0,
                                        display: Display::None,
                                        padding: UiRect::axes(px(8.0), px(5.0)),
                                        border: UiRect::all(px(1.2)),
                                        border_radius: BorderRadius::all(px(6.0)),
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.24, 0.30, 0.18)),
                                    BorderColor::all(Color::srgb(0.55, 0.74, 0.38)),
                                    ReviewAction::StartOllama,
                                    ReviewStartOllamaBtn,
                                ))
                                .observe(on_review_click)
                                .with_child((
                                    Text::new("Iniciar Ollama"),
                                    ui_font(11.5),
                                    TextColor(Color::srgb(0.94, 0.98, 0.88)),
                                ));
                            actions_row
                                .spawn((
                                    Node {
                                        flex_grow: 1.0,
                                        padding: UiRect::axes(px(8.0), px(5.0)),
                                        border: UiRect::all(px(1.2)),
                                        border_radius: BorderRadius::all(px(6.0)),
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                                    BorderColor::all(Color::srgb(0.62, 0.46, 0.28)),
                                    ReviewAction::ReexplainMove,
                                    ReviewReexplainBtn,
                                ))
                                .observe(on_review_click)
                                .with_child((
                                    Text::new("Re-explicar"),
                                    ui_font(11.5),
                                    TextColor(Color::srgb(0.96, 0.90, 0.80)),
                                ));
                        });
                });

            // Navegación de jugadas
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(5.0),
                    ..default()
                })
                .with_children(|nav| {
                    spawn_mini_btn(nav, ReviewAction::FirstMove, "<<");
                    spawn_mini_btn(nav, ReviewAction::PrevMove, "<");
                    nav.spawn((Node {
                        flex_grow: 1.0,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },))
                        .with_child((
                            Text::new("Jugada 0 / 0"),
                            ui_font(13.0),
                            TextLayout::justify(Justify::Center),
                            TextColor(Color::srgb(0.94, 0.86, 0.72)),
                            ReviewPlyStatusText,
                        ));
                    spawn_mini_btn(nav, ReviewAction::NextMove, ">");
                    spawn_mini_btn(nav, ReviewAction::LastMove, ">>");
                });

            // Tarjeta de análisis de la jugada actual
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(7.0),
                        padding: UiRect::all(px(11.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(9.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.17, 0.14, 0.115)),
                    BorderColor::all(Color::srgb(0.55, 0.42, 0.25)),
                ))
                .with_children(|card| {
                    card.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(8.0),
                        ..default()
                    })
                    .with_children(|top| {
                        top.spawn((
                            Text::new("1. ..."),
                            ui_font(16.0),
                            TextColor(Color::WHITE),
                            ReviewMoveTitleText,
                        ));
                        top.spawn((
                            Node {
                                padding: UiRect::axes(px(9.0), px(4.0)),
                                border: UiRect::all(px(1.2)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.22, 0.55, 0.35)),
                            BorderColor::all(Color::srgb(0.35, 0.82, 0.55)),
                            ReviewQualityBadgeBox,
                        ))
                        .with_child((
                            Text::new("Analizando"),
                            ui_font(12.5),
                            TextColor(Color::WHITE),
                            ReviewQualityBadgeText,
                        ));
                    });

                    card.spawn((
                        Text::new(""),
                        ui_font(11.5),
                        TextColor(Color::srgb(0.76, 0.70, 0.60)),
                        ReviewEvalText,
                    ));

                    card.spawn((
                        Text::new("Calculando evaluación táctica..."),
                        ui_font(13.0),
                        TextColor(Color::srgb(0.94, 0.90, 0.84)),
                        ReviewExplanationText,
                    ));

                    // Caja de mejor jugada (se oculta automáticamente si la jugada es Excelente)
                    card.spawn((
                        Node {
                            display: Display::None,
                            padding: UiRect::all(px(8.0)),
                            border: UiRect::all(px(1.2)),
                            border_radius: BorderRadius::all(px(7.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.11, 0.23, 0.21)),
                        BorderColor::all(Color::srgb(0.24, 0.78, 0.66)),
                        ReviewAlternativeBox,
                    ))
                    .with_child((
                        Text::new(""),
                        ui_font(13.0),
                        TextColor(Color::srgb(0.68, 0.98, 0.88)),
                        ReviewAlternativeText,
                    ));
                });

            // Lista compacta de jugadas con etiqueta de calidad
            panel.spawn((
                Text::new("Historial calificado (flechas ← / →)"),
                ui_font(12.5),
                TextColor(Color::srgb(0.86, 0.77, 0.61)),
            ));
            panel
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        padding: UiRect::all(px(9.0)),
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(8.0)),
                        overflow: Overflow::clip_y(),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.10, 0.08, 0.07)),
                    BorderColor::all(Color::srgb(0.30, 0.23, 0.17)),
                ))
                .with_child((
                    Text::new(""),
                    ui_font(12.0),
                    TextColor(Color::srgb(0.85, 0.80, 0.72)),
                    ReviewMoveListText,
                ));

            // Botones inferiores
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8.0),
                    ..default()
                })
                .with_children(|footer| {
                    spawn_footer_btn(
                        footer,
                        ReviewAction::ToggleFullscreen,
                        "Pantalla (F11)",
                        false,
                    );
                    spawn_footer_btn(footer, ReviewAction::BackToMenu, "Volver al Menú", true);
                });
        });
}

fn spawn_mini_btn(parent: &mut ChildSpawnerCommands, action: ReviewAction, label: &str) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10.0), px(6.0)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(6.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.24, 0.18, 0.14)),
            BorderColor::all(Color::srgb(0.60, 0.45, 0.28)),
            action,
        ))
        .observe(on_review_click)
        .with_child((
            Text::new(label),
            ui_font(13.0),
            TextColor(Color::srgb(0.96, 0.90, 0.80)),
        ));
}

fn spawn_action_chip(parent: &mut ChildSpawnerCommands, action: ReviewAction, label: &str) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                padding: UiRect::axes(px(8.0), px(5.0)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(6.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
            BorderColor::all(Color::srgb(0.50, 0.39, 0.26)),
            action,
        ))
        .observe(on_review_click)
        .with_child((
            Text::new(label),
            ui_font(11.5),
            TextColor(Color::srgb(0.94, 0.88, 0.78)),
        ));
}

fn spawn_footer_btn(
    parent: &mut ChildSpawnerCommands,
    action: ReviewAction,
    label: &str,
    accent: bool,
) {
    let (bg, border) = if accent {
        (Color::srgb(0.54, 0.35, 0.15), Color::srgb(0.90, 0.70, 0.35))
    } else {
        (Color::srgb(0.22, 0.17, 0.13), Color::srgb(0.56, 0.42, 0.26))
    };
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                padding: UiRect::axes(px(10.0), px(9.0)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(8.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            action,
        ))
        .observe(on_review_click)
        .with_child((
            Text::new(label),
            ui_font(13.0),
            TextColor(Color::srgb(0.98, 0.94, 0.86)),
        ));
}

fn on_review_click(
    click: On<PointerClick>,
    actions: Query<&ReviewAction>,
    mut commands: Commands,
    mut review: ResMut<ReviewSession>,
    mut registry: ResMut<LocalAiRegistry>,
    mut cache: ResMut<ReviewExplainCache>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
    mut windows: Query<&mut Window>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    let total = review.history.len();
    match *action {
        ReviewAction::FirstMove => {
            if total > 0 {
                review.current_ply = 0;
                review.last_ai_error = None;
                review.animate_ply = false;
                review.board_dirty = true;
                review.ui_dirty = true;
            }
        }
        ReviewAction::PrevMove => {
            if review.current_ply > 0 {
                review.current_ply -= 1;
                review.last_ai_error = None;
                review.animate_ply = true;
                review.board_dirty = true;
                review.ui_dirty = true;
                if let Some(ev) = review_sound_for_ply(&review, review.current_ply) {
                    sound_writer.write(ev);
                }
            }
        }
        ReviewAction::NextMove => {
            if review.current_ply + 1 < total {
                review.current_ply += 1;
                review.last_ai_error = None;
                review.animate_ply = true;
                review.board_dirty = true;
                review.ui_dirty = true;
                if let Some(ev) = review_sound_for_ply(&review, review.current_ply) {
                    sound_writer.write(ev);
                }
            }
        }
        ReviewAction::LastMove => {
            if total > 0 {
                review.current_ply = total - 1;
                review.last_ai_error = None;
                review.animate_ply = false;
                review.board_dirty = true;
                review.ui_dirty = true;
            }
        }
        ReviewAction::PrevAnalyzer => {
            registry.cycle_choice(-1);
            review.last_ai_error = None;
            review.ui_dirty = true;
        }
        ReviewAction::NextAnalyzer => {
            registry.cycle_choice(1);
            review.last_ai_error = None;
            review.ui_dirty = true;
        }
        ReviewAction::RescanAi => {
            review.last_ai_error = None;
            trigger_ai_rescan(&mut commands, &mut registry);
            review.ui_dirty = true;
        }
        ReviewAction::StartOllama => {
            if let Some(ref exe) = registry.ollama_exe
                && spawn_ollama_serve(exe)
            {
                cache.ollama_boot_timer = Some(1.8);
                review.last_ai_error = None;
                review.ui_dirty = true;
            }
        }
        ReviewAction::ReexplainMove => {
            let active = registry.resolve_active();
            let key = analyzer_cache_key(&active);
            cache.entries.remove(&(review.current_ply, key));
            review.last_ai_error = None;
            review.ui_dirty = true;
        }
        ReviewAction::ToggleFullscreen => {
            if let Ok(mut win) = windows.single_mut() {
                win.mode = match win.mode {
                    WindowMode::Windowed => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    }
                    _ => WindowMode::Windowed,
                };
            }
        }
        ReviewAction::BackToMenu => {
            next_state.set(AppState::Menu);
        }
    }
}

fn sync_review_overview(
    metrics: Res<BoardMetrics>,
    review: Res<ReviewSession>,
    registry: Res<LocalAiRegistry>,
    cache: Res<ReviewExplainCache>,
    mut sidebar_q: Query<&mut Node, With<ReviewSidebar>>,
    mut start_ollama_q: Query<
        &mut Node,
        (
            With<ReviewStartOllamaBtn>,
            Without<ReviewSidebar>,
            Without<ReviewAlternativeBox>,
        ),
    >,
    mut texts: ParamSet<(
        Query<&mut Text, With<ReviewAccuracyText>>,
        Query<&mut Text, With<ReviewCountsText>>,
        Query<&mut Text, With<ReviewAnalyzerValueText>>,
        Query<&mut Text, With<ReviewAnalyzerStatusText>>,
        Query<&mut Text, With<ReviewPlyStatusText>>,
        Query<&mut Text, With<ReviewMoveListText>>,
    )>,
) {
    if let Ok(mut node) = sidebar_q.single_mut() {
        node.width = px(metrics.sidebar_width.max(360.0));
    }
    if !review.ui_dirty && !registry.is_changed() {
        return;
    }

    if let Ok(mut start_node) = start_ollama_q.single_mut() {
        start_node.display = if registry.ollama_exe.is_some() && !registry.ollama_running {
            Display::Flex
        } else {
            Display::None
        };
    }

    if let Ok(mut txt) = texts.p0().single_mut() {
        if let Some(ref rep) = review.report {
            txt.0 = format!(
                "Precisión  •  {}: {:.0}%   |   {}: {:.0}%",
                review.white_faction.display_name(),
                rep.white_accuracy,
                review.black_faction.display_name(),
                rep.black_accuracy
            );
        } else {
            txt.0 = "Evaluando todas las jugadas con el motor...".to_string();
        }
    }

    if let Ok(mut txt) = texts.p1().single_mut() {
        if let Some(ref rep) = review.report {
            let w = &rep.white_counts;
            let b = &rep.black_counts;
            txt.0 = format!(
                "Blancas: {} !!  {} ✓  {} ?!  {} ?  {} ??\nNegras:  {} !!  {} ✓  {} ?!  {} ?  {} ??",
                w.excelente,
                w.buena,
                w.imprecision,
                w.error,
                w.error_grave,
                b.excelente,
                b.buena,
                b.imprecision,
                b.error,
                b.error_grave,
            );
        } else {
            txt.0 = String::new();
        }
    }

    if let Ok(mut txt) = texts.p2().single_mut() {
        txt.0 = registry.selected.label();
    }

    if let Ok(mut txt) = texts.p3().single_mut() {
        if registry.scanning {
            txt.0 = "Buscando Ollama / LM Studio locales...".to_string();
        } else if cache.ollama_boot_timer.is_some() {
            txt.0 = "Iniciando servicio Ollama local...".to_string();
        } else if let Some(ref err) = review.last_ai_error {
            txt.0 = format!("Aviso IA local: {err} (mostrando respaldo Rust)");
        } else {
            txt.0 = registry.status_summary();
        }
    }

    let total = review.history.len();
    if let Ok(mut txt) = texts.p4().single_mut() {
        if total == 0 {
            txt.0 = "Sin jugadas".to_string();
        } else {
            txt.0 = format!("Jugada {} / {}", review.current_ply + 1, total);
        }
    }

    if let Ok(mut txt) = texts.p5().single_mut() {
        if let Some(ref rep) = review.report {
            let start = review.current_ply.saturating_sub(5);
            let end = (start + 12).min(rep.moves.len());
            let mut lines = Vec::new();
            for (idx, mv) in rep.moves.iter().enumerate().take(end).skip(start) {
                let prefix = if idx == review.current_ply {
                    "▶ "
                } else {
                    "  "
                };
                let side = match mv.mover {
                    ChessColor::White => format!("{}.", mv.move_number),
                    ChessColor::Black => format!("{}...", mv.move_number),
                };
                lines.push(format!(
                    "{prefix}{side} {} [{}] ({})",
                    mv.played_san,
                    mv.quality.symbol(),
                    mv.quality.label()
                ));
            }
            txt.0 = lines.join("\n");
        } else {
            txt.0 = "Preparando lista de jugadas...".to_string();
        }
    }
}

fn sync_review_move_card(
    mut review: ResMut<ReviewSession>,
    mut badge_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (With<ReviewQualityBadgeBox>, Without<ReviewAlternativeBox>),
    >,
    mut alt_box_q: Query<&mut Node, With<ReviewAlternativeBox>>,
    mut texts: ParamSet<(
        Query<&mut Text, With<ReviewMoveTitleText>>,
        Query<&mut Text, With<ReviewQualityBadgeText>>,
        Query<&mut Text, With<ReviewEvalText>>,
        Query<&mut Text, With<ReviewExplanationText>>,
        Query<&mut Text, With<ReviewAlternativeText>>,
    )>,
) {
    if !review.ui_dirty {
        return;
    }

    let Some(ref rep) = review.report else {
        review.ui_dirty = false;
        return;
    };
    if rep.moves.is_empty() {
        if let Ok(mut txt) = texts.p0().single_mut() {
            txt.0 = "Partida sin movimientos".to_string();
        }
        review.ui_dirty = false;
        return;
    }

    let idx = review.current_ply.min(rep.moves.len() - 1);
    let mv = &rep.moves[idx];
    let faction = review.faction_for(mv.mover);
    let [r, g, b] = mv.quality.rgb();

    if let Ok(mut txt) = texts.p0().single_mut() {
        let num = match mv.mover {
            ChessColor::White => format!("{}.", mv.move_number),
            ChessColor::Black => format!("{}...", mv.move_number),
        };
        txt.0 = format!("{num} {}  •  {}", mv.played_san, faction.display_name());
    }

    if let Ok((mut bg, mut border)) = badge_q.single_mut() {
        *bg = BackgroundColor(Color::srgb(r * 0.65, g * 0.65, b * 0.65));
        *border = BorderColor::all(Color::srgb(r, g, b));
    }

    if let Ok(mut txt) = texts.p1().single_mut() {
        txt.0 = format!("{} {}", mv.quality.symbol(), mv.quality.label());
    }

    if let Ok(mut txt) = texts.p2().single_mut() {
        let pending_tag = if review.ai_pending_ply == Some(idx) {
            "  •  Consultando IA local..."
        } else {
            ""
        };
        let eval_pawns = (mv.eval_after_cp as f32) / 100.0;
        let loss_pawns = (mv.cp_loss as f32) / 100.0;
        txt.0 = format!(
            "Analizador: {}  •  Eval: {:+.1}  (pérdida: {:.1}){}",
            mv.analyzer_used, eval_pawns, loss_pawns, pending_tag
        );
    }

    if let Ok(mut txt) = texts.p3().single_mut() {
        txt.0 = mv.explanation.clone();
    }

    // Regla estricta: si la jugada es Excelente, NO mostrar sugerencia alternativa
    let show_alt = mv.quality != MoveQuality::Excelente && mv.best_move_san.is_some();
    if let Ok(mut box_node) = alt_box_q.single_mut() {
        box_node.display = if show_alt {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut txt) = texts.p4().single_mut() {
        if show_alt {
            if let Some(ref best) = mv.best_move_san {
                txt.0 =
                    format!("Mejor jugada sugerida: {best}  (resaltada en turquesa en el tablero)");
            }
        } else {
            txt.0 = String::new();
        }
    }

    review.ui_dirty = false;
}
