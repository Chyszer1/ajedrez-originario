use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};
use chess_core::{Color as ChessColor, GameMode, GameStatus, Role, bot_profile};

use crate::assets::PieceSprites;
use crate::prefs::UserPreferences;
use crate::sound::{ChessSoundEvent, SoundSettings, sound_for_move};
use crate::state::{AppState, BoardMetrics, GameSession, PieceSetStyle, ReviewSession};
use crate::theme::{scaled_font, set_text_if_changed, ui_font};

mod clocks;
mod export;

use clocks::{format_clock, sync_hud_clocks_and_advantage, tick_chess_clocks};
pub(crate) use export::copy_text_to_windows_clipboard;
use export::{current_utc_pgn_date, export_pgn_file_and_clipboard};

#[derive(Component, Clone, Copy)]
enum HudAction {
    Undo,
    Restart,
    FlipBoard,
    Resign,
    ClaimDraw,
    ExportPgn,
    ReviewGame,
    BackToMenu,
    ToggleBoardFocus,
    ToggleFullscreen,
    TogglePieceStyle,
    ToggleSound,
    Promote(Role),
    ConfirmPlannedDrawClaim,
    PlayPlannedWithoutDrawClaim,
    CancelPlannedDrawClaim,
}

#[derive(Component)]
struct SidebarPanel;

#[derive(Component)]
struct FloatingExpandBar;

#[derive(Component)]
struct SideBadgeCrest(ChessColor);

#[derive(Component)]
struct SideBadgeLabel(ChessColor);

#[derive(Component)]
struct SideClockCard(ChessColor);

#[derive(Component)]
struct SideClockText(ChessColor);

#[derive(Component)]
struct SideAdvantageText(ChessColor);

#[derive(Component)]
struct PgnBtnLabel;

#[derive(Component)]
struct UndoBtn;

#[derive(Component)]
struct ClaimDrawBtn;

#[derive(Component)]
struct ClaimDrawLabel;

#[derive(Component)]
struct RestartBtn;

#[derive(Component)]
struct RestartBtnLabel;

#[derive(Component)]
struct ResignBtn;

#[derive(Component)]
struct ResignBtnLabel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmActionKind {
    Restart,
    Resign,
}

#[derive(Resource, Default, Debug)]
struct PendingConfirmAction {
    active: Option<(ConfirmActionKind, f32)>,
}

#[derive(Component)]
struct TurnBannerText;

#[derive(Component)]
struct TurnCrestIcon;

#[derive(Component)]
struct SelectedPieceIcon;

#[derive(Component)]
struct SelectedPieceText;

#[derive(Component)]
struct HistoryText;

#[derive(Component)]
struct CapturedCrest(ChessColor);

#[derive(Component)]
struct CapturedLabel(ChessColor);

#[derive(Component)]
struct CapturedTopRow;

#[derive(Component)]
struct CapturedBottomRow;

#[derive(Component)]
struct FullscreenHudLabel;

#[derive(Component)]
struct PieceStyleHudLabel;

#[derive(Component)]
struct SoundHudLabel;

#[derive(Component)]
struct PromotionModal;

#[derive(Component)]
struct PromoCardIcon(Role);

#[derive(Component)]
struct PromoCardLabel(Role);

#[derive(Component)]
struct DrawClaimModal;

#[derive(Component)]
struct DrawClaimModalText;

#[derive(Component)]
struct GameOverBanner;

#[derive(Component)]
struct GameOverText;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingConfirmAction>()
            .add_systems(OnEnter(AppState::Playing), setup_hud)
            .add_systems(
                Update,
                (
                    handle_hud_hotkeys,
                    tick_chess_clocks,
                    sync_hud_layout_and_turn,
                    sync_hud_factions_and_captures,
                    sync_hud_clocks_and_advantage,
                    sync_draw_claim_modal,
                    sync_sound_hud_label,
                    clear_hud_dirty,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn handle_hud_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<GameSession>,
    mut confirm: ResMut<PendingConfirmAction>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        session.sidebar_collapsed = !session.sidebar_collapsed;
        session.hud_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        session.manual_flip = !session.manual_flip;
        session.board_dirty = true;
        session.hud_dirty = true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if session.pending_draw_claim.is_some() {
            session.cancel_pending_draw_claim();
            return;
        }
        if confirm.active.take().is_some() {
            return;
        }
        if session.selected.is_some() {
            session.selected = None;
            session.legal_targets.clear();
            session.board_dirty = true;
            session.hud_dirty = true;
        }
    }
}

fn setup_hud(
    mut commands: Commands,
    session: Res<GameSession>,
    metrics: Res<BoardMetrics>,
    sprites: Res<PieceSprites>,
    prefs: Res<UserPreferences>,
) {
    let ts = prefs.text_scale;
    let mode_label = match session.mode {
        GameMode::LocalTwoPlayer => "Modo: 2 Jugadores (Local)".to_string(),
        GameMode::VsAi { bot_id, .. } => {
            let bp = bot_profile(bot_id);
            format!(
                "Bot: {} ({} ~{} Elo)\n{}",
                bp.name,
                bp.rating.stars(),
                bp.estimated_elo,
                bp.style.display_name()
            )
        }
    };

    let white_faction = session.faction_for(ChessColor::White);
    let black_faction = session.faction_for(ChessColor::Black);

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16.0),
                top: px(16.0),
                bottom: px(16.0),
                width: px(metrics.sidebar_width.max(340.0)),
                flex_direction: FlexDirection::Column,
                row_gap: px(9.0),
                padding: UiRect::all(px(16.0)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.13, 0.105, 0.092)),
            BorderColor::all(Color::srgb(0.45, 0.33, 0.21)),
            SidebarPanel,
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|panel| {
            // Cabecera con logo del juego
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(12.0),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn((
                        ImageNode::new(sprites.app_logo()),
                        Node {
                            width: px(44.0),
                            height: px(44.0),
                            ..default()
                        },
                    ));
                    hdr.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2.0),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn((
                            Text::new("AJEDREZ ORIGINARIO"),
                            scaled_font(19.5, ts),
                            TextColor(Color::srgb(0.95, 0.85, 0.65)),
                        ));
                        col.spawn((
                            Text::new(mode_label),
                            scaled_font(13.0, ts),
                            TextColor(Color::srgb(0.75, 0.68, 0.58)),
                        ));
                    });
                });

            // Tarjetas de ambos bandos con escudos, ventaja material (+3) y reloj
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8.0),
                    ..default()
                })
                .with_children(|vs_row| {
                    for (color, faction) in [
                        (ChessColor::White, white_faction),
                        (ChessColor::Black, black_faction),
                    ] {
                        let side_tag = match color {
                            ChessColor::White => "Blancas",
                            ChessColor::Black => "Negras",
                        };
                        let init_clock =
                            format_clock(session.time_control, session.white_time_secs);
                        vs_row
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(4.0),
                                    padding: UiRect::axes(px(8.0), px(6.0)),
                                    border: UiRect::all(px(1.2)),
                                    border_radius: BorderRadius::all(px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.17, 0.135, 0.11)),
                                BorderColor::all(Color::srgb(0.36, 0.27, 0.19)),
                                SideClockCard(color),
                            ))
                            .with_children(|badge| {
                                badge
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: px(6.0),
                                        ..default()
                                    })
                                    .with_children(|top_row| {
                                        top_row.spawn((
                                            ImageNode::new(sprites.crest(faction)),
                                            Node {
                                                width: px(24.0),
                                                height: px(24.0),
                                                ..default()
                                            },
                                            SideBadgeCrest(color),
                                        ));
                                        top_row.spawn((
                                            Text::new(format!(
                                                "{} ({})",
                                                faction.display_name(),
                                                side_tag
                                            )),
                                            ui_font(11.5),
                                            TextColor(Color::srgb(0.90, 0.84, 0.74)),
                                            SideBadgeLabel(color),
                                        ));
                                    });
                                badge
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::SpaceBetween,
                                        ..default()
                                    })
                                    .with_children(|bot_row| {
                                        bot_row.spawn((
                                            Text::new(""),
                                            ui_font(12.0),
                                            TextColor(Color::srgb(0.55, 0.88, 0.62)),
                                            SideAdvantageText(color),
                                        ));
                                        bot_row.spawn((
                                            Text::new(init_clock),
                                            ui_font(14.5),
                                            TextColor(Color::srgb(0.98, 0.90, 0.72)),
                                            SideClockText(color),
                                        ));
                                    });
                            });
                    }
                });

            // Turno / Estado
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10.0),
                        padding: UiRect::all(px(10.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                    BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                ))
                .with_children(|turn_box| {
                    turn_box.spawn((
                        ImageNode::new(sprites.crest(white_faction)),
                        Node {
                            width: px(30.0),
                            height: px(30.0),
                            ..default()
                        },
                        TurnCrestIcon,
                    ));
                    turn_box.spawn((
                        Text::new(""),
                        ui_font(15.0),
                        TextColor(Color::srgb(0.98, 0.94, 0.86)),
                        TurnBannerText,
                    ));
                });

            // Pieza seleccionada
            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10.0),
                        min_height: px(36.0),
                        padding: UiRect::axes(px(8.0), px(6.0)),
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                    BorderColor::all(Color::srgb(0.28, 0.22, 0.17)),
                ))
                .with_children(|sel| {
                    sel.spawn((
                        ImageNode::new(sprites.get(white_faction, Role::King)),
                        Node {
                            width: px(30.0),
                            height: px(30.0),
                            display: Display::None,
                            ..default()
                        },
                        SelectedPieceIcon,
                    ));
                    sel.spawn((
                        Text::new("Haz clic en una pieza propia para ver su nombre y jugadas."),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.84, 0.78, 0.68)),
                        SelectedPieceText,
                    ));
                });

            // Capturas
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        ImageNode::new(sprites.crest(black_faction)),
                        Node {
                            width: px(18.0),
                            height: px(18.0),
                            ..default()
                        },
                        CapturedCrest(ChessColor::Black),
                    ));
                    row.spawn((
                        Text::new(format!("Capturas de {}:", black_faction.display_name())),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.76, 0.68, 0.58)),
                        CapturedLabel(ChessColor::Black),
                    ));
                });
            panel.spawn((
                Node {
                    min_height: px(26.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(4.0),
                    row_gap: px(4.0),
                    ..default()
                },
                CapturedTopRow,
            ));

            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        ImageNode::new(sprites.crest(white_faction)),
                        Node {
                            width: px(18.0),
                            height: px(18.0),
                            ..default()
                        },
                        CapturedCrest(ChessColor::White),
                    ));
                    row.spawn((
                        Text::new(format!("Capturas de {}:", white_faction.display_name())),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.76, 0.68, 0.58)),
                        CapturedLabel(ChessColor::White),
                    ));
                });
            panel.spawn((
                Node {
                    min_height: px(26.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(4.0),
                    row_gap: px(4.0),
                    ..default()
                },
                CapturedBottomRow,
            ));

            // Historial
            panel.spawn((
                Text::new("Últimas jugadas"),
                ui_font(13.5),
                TextColor(Color::srgb(0.88, 0.78, 0.62)),
            ));
            panel
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        padding: UiRect::all(px(10.0)),
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(8.0)),
                        overflow: Overflow::clip_y(),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.10, 0.08, 0.07)),
                    BorderColor::all(Color::srgb(0.30, 0.23, 0.17)),
                ))
                .with_child((
                    Text::new("Aún no hay jugadas."),
                    ui_font(13.0),
                    TextColor(Color::srgb(0.85, 0.80, 0.72)),
                    HistoryText,
                ));

            // Banner fin de partida
            panel
                .spawn((
                    Node {
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        row_gap: px(8.0),
                        padding: UiRect::all(px(10.0)),
                        border: UiRect::all(px(2.0)),
                        border_radius: BorderRadius::all(px(8.0)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.36, 0.22, 0.10)),
                    BorderColor::all(Color::srgb(0.95, 0.78, 0.36)),
                    GameOverBanner,
                ))
                .with_children(|banner| {
                    banner.spawn((
                        Text::new(""),
                        ui_font(15.0),
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::WHITE),
                        GameOverText,
                    ));
                    banner
                        .spawn((
                            Node {
                                padding: UiRect::axes(px(10.0), px(8.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(7.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.66, 0.44, 0.16)),
                            BorderColor::all(Color::srgb(0.98, 0.84, 0.42)),
                            HudAction::ReviewGame,
                        ))
                        .observe(on_hud_click)
                        .with_child((
                            Text::new("Analizar y Revisar Partida"),
                            ui_font(14.0),
                            TextLayout::justify(Justify::Center),
                            TextColor(Color::WHITE),
                        ));
                });

            // Cambio rápido de estilo de piezas (Originarias <-> Clásicas)
            panel
                .spawn((
                    Node {
                        padding: UiRect::axes(px(10.0), px(7.0)),
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                    BorderColor::all(Color::srgb(0.54, 0.41, 0.25)),
                    HudAction::TogglePieceStyle,
                ))
                .observe(on_hud_click)
                .with_child((
                    Text::new(piece_style_label(session.piece_style)),
                    ui_font(13.0),
                    TextColor(Color::srgb(0.95, 0.89, 0.78)),
                    PieceStyleHudLabel,
                ));

            // Botones de vista
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(8.0), px(8.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.19, 0.16, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                        HudAction::ToggleBoardFocus,
                    ))
                    .observe(on_hud_click)
                    .with_child((
                        Text::new("Solo Tablero (Tab)"),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                    ));

                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(8.0), px(8.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.19, 0.16, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                        HudAction::ToggleFullscreen,
                    ))
                    .observe(on_hud_click)
                    .with_child((
                        Text::new("Pantalla Completa (F11)"),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                        FullscreenHudLabel,
                    ));

                    row.spawn((
                        Node {
                            padding: UiRect::axes(px(10.0), px(8.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.19, 0.16, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                        HudAction::ToggleSound,
                    ))
                    .observe(on_hud_click)
                    .with_child((
                        Text::new("Sonido: Sí"),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                        SoundHudLabel,
                    ));
                });

            // Botones de partida (fila 1 y fila 2)
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    let buttons = [
                        (HudAction::Undo, "Deshacer"),
                        (HudAction::FlipBoard, "Girar (F)"),
                        (HudAction::Resign, "Rendirse"),
                    ];
                    for (action, label) in buttons {
                        let mut cmd = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(6.0), px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.18, 0.14)),
                            BorderColor::all(Color::srgb(0.58, 0.43, 0.26)),
                            action,
                        ));
                        if matches!(action, HudAction::Undo) {
                            cmd.insert(UndoBtn);
                        } else if matches!(action, HudAction::Resign) {
                            cmd.insert(ResignBtn);
                        }
                        cmd.observe(on_hud_click).with_children(|b| {
                            let mut tc = b.spawn((
                                Text::new(label),
                                ui_font(12.5),
                                TextColor(Color::srgb(0.96, 0.90, 0.80)),
                            ));
                            if matches!(action, HudAction::Resign) {
                                tc.insert(ResignBtnLabel);
                            }
                        });
                    }
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            display: Display::None,
                            padding: UiRect::axes(px(6.0), px(7.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.20, 0.26, 0.30)),
                        BorderColor::all(Color::srgb(0.42, 0.72, 0.84)),
                        HudAction::ClaimDraw,
                        ClaimDrawBtn,
                    ))
                    .observe(on_hud_click)
                    .with_child((
                        Text::new("Reclamar Tablas"),
                        ui_font(11.5),
                        TextColor(Color::WHITE),
                        ClaimDrawLabel,
                    ));
                });

            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    let buttons = [
                        (HudAction::Restart, "Reiniciar"),
                        (HudAction::ReviewGame, "Revisar"),
                        (HudAction::BackToMenu, "Menú"),
                    ];
                    for (action, label) in buttons {
                        let mut cmd = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(6.0), px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.18, 0.14)),
                            BorderColor::all(Color::srgb(0.58, 0.43, 0.26)),
                            action,
                        ));
                        if matches!(action, HudAction::Restart) {
                            cmd.insert(RestartBtn);
                        }
                        cmd.observe(on_hud_click).with_children(|b| {
                            let mut tc = b.spawn((
                                Text::new(label),
                                ui_font(12.5),
                                TextColor(Color::srgb(0.96, 0.90, 0.80)),
                            ));
                            if matches!(action, HudAction::Restart) {
                                tc.insert(RestartBtnLabel);
                            }
                        });
                    }

                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(6.0), px(7.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.19, 0.22, 0.16)),
                        BorderColor::all(Color::srgb(0.45, 0.62, 0.36)),
                        HudAction::ExportPgn,
                    ))
                    .observe(on_hud_click)
                    .with_child((
                        Text::new("Exportar PGN"),
                        ui_font(12.0),
                        TextColor(Color::srgb(0.90, 0.96, 0.84)),
                        PgnBtnLabel,
                    ));
                });
        });

    // Barra flotante cuando el tablero está en modo "Solo Tablero"
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(16.0),
                top: px(16.0),
                display: Display::None,
                flex_direction: FlexDirection::Row,
                column_gap: px(8.0),
                ..default()
            },
            FloatingExpandBar,
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    padding: UiRect::axes(px(12.0), px(8.0)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.14, 0.11, 0.095, 0.92)),
                BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                HudAction::ToggleBoardFocus,
            ))
            .observe(on_hud_click)
            .with_child((
                Text::new("Mostrar Panel (Tab)"),
                ui_font(13.0),
                TextColor(Color::srgb(0.96, 0.90, 0.80)),
            ));

            bar.spawn((
                Node {
                    padding: UiRect::axes(px(12.0), px(8.0)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.14, 0.11, 0.095, 0.92)),
                BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                HudAction::ToggleFullscreen,
            ))
            .observe(on_hud_click)
            .with_child((
                Text::new("F11"),
                ui_font(13.0),
                TextColor(Color::srgb(0.96, 0.90, 0.80)),
            ));
        });

    // Modal de promoción de peón
    let promo_roles = [Role::Queen, Role::Rook, Role::Bishop, Role::Knight];
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                right: px(0.0),
                top: px(0.0),
                bottom: px(0.0),
                display: Display::None,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.03, 0.02, 0.72)),
            PromotionModal,
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(14.0),
                        padding: UiRect::all(px(22.0)),
                        border: UiRect::all(px(2.0)),
                        border_radius: BorderRadius::all(px(12.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.12, 0.10)),
                    BorderColor::all(Color::srgb(0.85, 0.68, 0.35)),
                ))
                .with_children(|modal| {
                    modal.spawn((
                        Text::new("Elige la pieza de promoción"),
                        ui_font(20.0),
                        TextColor(Color::srgb(0.96, 0.88, 0.72)),
                    ));
                    modal
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(12.0),
                            ..default()
                        })
                        .with_children(|cards| {
                            for role in promo_roles {
                                cards
                                    .spawn((
                                        Node {
                                            width: px(126.0),
                                            flex_direction: FlexDirection::Column,
                                            align_items: AlignItems::Center,
                                            row_gap: px(8.0),
                                            padding: UiRect::all(px(10.0)),
                                            border: UiRect::all(px(1.5)),
                                            border_radius: BorderRadius::all(px(10.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                                        BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                                        HudAction::Promote(role),
                                    ))
                                    .observe(on_hud_click)
                                    .with_children(|card| {
                                        card.spawn((
                                            ImageNode::new(sprites.get(white_faction, role)),
                                            Node {
                                                width: px(64.0),
                                                height: px(64.0),
                                                ..default()
                                            },
                                            PromoCardIcon(role),
                                        ));
                                        card.spawn((
                                            Text::new(white_faction.piece_title(role)),
                                            ui_font(12.5),
                                            TextLayout::justify(Justify::Center),
                                            TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                            PromoCardLabel(role),
                                        ));
                                    });
                            }
                        });
                });
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                right: px(0.0),
                top: px(0.0),
                bottom: px(0.0),
                display: Display::None,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.03, 0.02, 0.72)),
            DrawClaimModal,
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: px(460.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(12.0),
                        padding: UiRect::all(px(20.0)),
                        border: UiRect::all(px(2.0)),
                        border_radius: BorderRadius::all(px(12.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.12, 0.10)),
                    BorderColor::all(Color::srgb(0.85, 0.68, 0.35)),
                ))
                .with_children(|modal| {
                    modal.spawn((
                        Text::new("Reclamación FIDE por jugada prevista"),
                        ui_font(18.0),
                        TextColor(Color::srgb(0.96, 0.88, 0.72)),
                    ));
                    modal.spawn((
                        Text::new(""),
                        ui_font(13.5),
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::srgb(0.88, 0.82, 0.72)),
                        DrawClaimModalText,
                    ));
                    modal
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(10.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            for (act, lbl, bg, bd) in [
                                (
                                    HudAction::ConfirmPlannedDrawClaim,
                                    "Reclamar tablas",
                                    Color::srgb(0.24, 0.42, 0.24),
                                    Color::srgb(0.55, 0.84, 0.52),
                                ),
                                (
                                    HudAction::PlayPlannedWithoutDrawClaim,
                                    "Solo jugar",
                                    Color::srgb(0.32, 0.24, 0.16),
                                    Color::srgb(0.75, 0.58, 0.34),
                                ),
                                (
                                    HudAction::CancelPlannedDrawClaim,
                                    "Cancelar (Esc)",
                                    Color::srgb(0.24, 0.18, 0.14),
                                    Color::srgb(0.58, 0.43, 0.26),
                                ),
                            ] {
                                btns.spawn((
                                    Node {
                                        padding: UiRect::axes(px(12.0), px(8.0)),
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::all(px(8.0)),
                                        ..default()
                                    },
                                    BackgroundColor(bg),
                                    BorderColor::all(bd),
                                    act,
                                ))
                                .observe(on_hud_click)
                                .with_child((
                                    Text::new(lbl),
                                    ui_font(13.0),
                                    TextColor(Color::WHITE),
                                ));
                            }
                        });
                });
        });
}

fn on_hud_click(
    click: On<PointerClick>,
    actions: Query<&HudAction>,
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut confirm: ResMut<PendingConfirmAction>,
    mut sound_settings: ResMut<SoundSettings>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
    mut windows: Query<&mut Window>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        HudAction::Undo => {
            confirm.active = None;
            let _ = session.undo_last_human_turn();
        }
        HudAction::Restart => {
            if (session.game.history().is_empty() && !session.game.status().is_over())
                || matches!(confirm.active, Some((ConfirmActionKind::Restart, _)))
            {
                confirm.active = None;
                session.reset();
            } else {
                confirm.active = Some((ConfirmActionKind::Restart, 3.5));
            }
        }
        HudAction::FlipBoard => {
            confirm.active = None;
            session.manual_flip = !session.manual_flip;
            session.board_dirty = true;
            session.hud_dirty = true;
        }
        HudAction::Resign => {
            if !session.game.status().is_over() {
                if matches!(confirm.active, Some((ConfirmActionKind::Resign, _))) {
                    confirm.active = None;
                    let loser = match session.mode {
                        GameMode::LocalTwoPlayer => session.game.turn(),
                        GameMode::VsAi { human_color, .. } => human_color,
                    };
                    session.game.resign(loser);
                    sound_writer.write(ChessSoundEvent::GameOver);
                    session.mark_forced_end();
                } else {
                    confirm.active = Some((ConfirmActionKind::Resign, 3.5));
                }
            }
        }
        HudAction::ClaimDraw => {
            if session.game.rule_profile().is_competitive() && session.game.claim_draw().is_ok() {
                sound_writer.write(ChessSoundEvent::GameOver);
                session.mark_forced_end();
            }
        }
        HudAction::ExportPgn => {
            let white_name = session.faction_for(ChessColor::White).display_name();
            let black_name = session.faction_for(ChessColor::Black).display_name();
            let event = match session.mode {
                GameMode::LocalTwoPlayer => "Partida Local".to_string(),
                GameMode::VsAi { bot_id, .. } => format!("Vs {}", bot_profile(bot_id).name),
            };
            let date_str = current_utc_pgn_date();
            let pgn = session.game.to_pgn_full(
                white_name,
                black_name,
                &event,
                date_str.as_deref(),
                Some("1"),
                Some(session.time_control),
            );
            let msg = export_pgn_file_and_clipboard(&pgn);
            session.pgn_feedback = Some((msg, 4.5));
        }
        HudAction::ReviewGame => {
            if !session.game.history().is_empty() {
                commands.insert_resource(ReviewSession::from_game_session(&session));
                next_state.set(AppState::Review);
            }
        }
        HudAction::BackToMenu => {
            next_state.set(AppState::Menu);
        }
        HudAction::ToggleBoardFocus => {
            session.sidebar_collapsed = !session.sidebar_collapsed;
            session.hud_dirty = true;
        }
        HudAction::ToggleFullscreen => {
            if let Ok(mut win) = windows.single_mut() {
                win.mode = match win.mode {
                    WindowMode::Windowed => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    }
                    _ => WindowMode::Windowed,
                };
            }
            session.hud_dirty = true;
        }
        HudAction::TogglePieceStyle => {
            session.toggle_piece_style();
        }
        HudAction::ToggleSound => {
            sound_settings.enabled = !sound_settings.enabled;
        }
        HudAction::Promote(role) => {
            if let Some((from, to)) = session.pending_promotion.take() {
                if session.game.rule_profile().is_competitive()
                    && let Some(mv) = session.game.find_legal_move(from, to, Some(role))
                    && let Some(reason) = session.game.can_claim_draw_after_move(&mv)
                {
                    session.pending_draw_claim = Some((from, to, Some(role), reason));
                    session.selected = None;
                    session.legal_targets.clear();
                    session.board_dirty = true;
                    session.hud_dirty = true;
                    return;
                }
                let mover = session.game.turn();
                if session.game.try_make_move(from, to, Some(role)).is_ok() {
                    session.record_move_played(mover);
                    let status = session.game.status();
                    if let Some(last) = session.game.last_move() {
                        sound_writer.write(sound_for_move(
                            &last.san,
                            last.captured.is_some(),
                            &status,
                        ));
                    }
                    session.animate_last_move = true;
                }
                session.selected = None;
                session.legal_targets.clear();
                session.board_dirty = true;
                session.hud_dirty = true;
            }
        }
        HudAction::ConfirmPlannedDrawClaim => {
            if let Some((san, captured, status)) = session.resolve_pending_draw_claim(true) {
                sound_writer.write(sound_for_move(&san, captured, &status));
                if status.is_over() {
                    sound_writer.write(ChessSoundEvent::GameOver);
                }
            }
        }
        HudAction::PlayPlannedWithoutDrawClaim => {
            if let Some((san, captured, status)) = session.resolve_pending_draw_claim(false) {
                sound_writer.write(sound_for_move(&san, captured, &status));
            }
        }
        HudAction::CancelPlannedDrawClaim => {
            session.cancel_pending_draw_claim();
        }
    }
}

fn sync_draw_claim_modal(
    session: Res<GameSession>,
    mut modal_q: Query<&mut Node, With<DrawClaimModal>>,
    mut txt_q: Query<&mut Text, With<DrawClaimModalText>>,
) {
    let Ok(mut modal) = modal_q.single_mut() else {
        return;
    };
    let next_disp = if session.pending_draw_claim.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if modal.display != next_disp {
        modal.display = next_disp;
    }
    if let Some((_, _, _, reason)) = session.pending_draw_claim
        && let Ok(mut txt) = txt_q.single_mut()
    {
        let next = format!(
            "Al jugar ese movimiento se configura causal de {}. ¿Quieres reclamar tablas, jugar sin reclamar o cancelar?",
            reason.label()
        );
        set_text_if_changed(&mut txt, &next);
    }
}

fn sync_sound_hud_label(
    settings: Res<SoundSettings>,
    mut q: Query<&mut Text, With<SoundHudLabel>>,
) {
    if let Ok(mut txt) = q.single_mut() {
        let next = if settings.enabled {
            "Sonido (M): Sí"
        } else {
            "Sonido (M): No"
        };
        set_text_if_changed(&mut txt, next);
    }
}

fn clear_hud_dirty(mut session: ResMut<GameSession>) {
    session.hud_dirty = false;
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_hud_layout_and_turn(
    session: Res<GameSession>,
    metrics: Res<BoardMetrics>,
    windows: Query<&Window>,
    sprites: Res<PieceSprites>,
    mut sidebar_q: Query<
        &mut Node,
        (
            With<SidebarPanel>,
            Without<FloatingExpandBar>,
            Without<SelectedPieceIcon>,
        ),
    >,
    mut float_bar_q: Query<
        &mut Node,
        (
            With<FloatingExpandBar>,
            Without<SidebarPanel>,
            Without<SelectedPieceIcon>,
        ),
    >,
    mut turn_crest_q: Query<&mut ImageNode, (With<TurnCrestIcon>, Without<SelectedPieceIcon>)>,
    mut turn_q: Query<
        &mut Text,
        (
            With<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<FullscreenHudLabel>,
            Without<PieceStyleHudLabel>,
        ),
    >,
    mut sel_icon_q: Query<
        (&mut ImageNode, &mut Node),
        (
            With<SelectedPieceIcon>,
            Without<TurnCrestIcon>,
            Without<SidebarPanel>,
            Without<FloatingExpandBar>,
        ),
    >,
    mut selected_q: Query<
        &mut Text,
        (
            With<SelectedPieceText>,
            Without<TurnBannerText>,
            Without<HistoryText>,
            Without<FullscreenHudLabel>,
            Without<PieceStyleHudLabel>,
        ),
    >,
    mut history_q: Query<
        &mut Text,
        (
            With<HistoryText>,
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<FullscreenHudLabel>,
            Without<PieceStyleHudLabel>,
        ),
    >,
    mut fs_lbl_q: Query<
        &mut Text,
        (
            With<FullscreenHudLabel>,
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<PieceStyleHudLabel>,
        ),
    >,
    mut style_lbl_q: Query<
        &mut Text,
        (
            With<PieceStyleHudLabel>,
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<FullscreenHudLabel>,
        ),
    >,
) {
    if let Ok(win) = windows.single()
        && let Ok(mut txt) = fs_lbl_q.single_mut()
    {
        let next = match win.mode {
            WindowMode::Windowed => "Pantalla Completa (F11)",
            _ => "Modo Ventana (F11)",
        };
        set_text_if_changed(&mut txt, next);
    }

    if !session.hud_dirty {
        return;
    }

    if let Ok(mut txt) = style_lbl_q.single_mut() {
        txt.0 = piece_style_label(session.piece_style);
    }

    if let Ok(mut sb) = sidebar_q.single_mut() {
        if session.sidebar_collapsed {
            sb.display = Display::None;
        } else {
            sb.display = Display::Flex;
            sb.width = px(metrics.sidebar_width.max(340.0));
        }
    }
    if let Ok(mut fb) = float_bar_q.single_mut() {
        fb.display = if session.sidebar_collapsed {
            Display::Flex
        } else {
            Display::None
        };
    }

    let turn = session.game.turn();
    let turn_faction = session.faction_for(turn);
    let side_label = match turn {
        ChessColor::White => "Blancas",
        ChessColor::Black => "Negras",
    };

    if let Ok(mut crest_img) = turn_crest_q.single_mut() {
        crest_img.image = sprites.crest(turn_faction);
    }

    if let Ok(mut txt) = turn_q.single_mut() {
        txt.0 = if session.ai_thinking {
            format!(
                "Pensando IA: {} ({})...",
                turn_faction.display_name(),
                side_label
            )
        } else {
            match session.game.status() {
                GameStatus::Check(_) => format!(
                    "Turno: {} ({}) — ¡JAQUE!",
                    turn_faction.display_name(),
                    side_label
                ),
                GameStatus::Checkmate { winner } => {
                    let wf = session.faction_for(winner);
                    format!("¡Jaque Mate! Ganó {}", wf.display_name())
                }
                GameStatus::Timeout { winner } => {
                    let wf = session.faction_for(winner);
                    format!("¡Tiempo agotado! Ganó {}", wf.display_name())
                }
                GameStatus::Resigned { winner } => {
                    let wf = session.faction_for(winner);
                    format!("¡Abandono! Ganó {}", wf.display_name())
                }
                GameStatus::DeclaredWin { winner } => {
                    let wf = session.faction_for(winner);
                    format!(
                        "Fin ({}): Ganó {}",
                        session.game.status().pgn_result_str(),
                        wf.display_name()
                    )
                }
                GameStatus::Stalemate
                | GameStatus::DrawInsufficientMaterial
                | GameStatus::DrawTimeoutInsufficientMaterial
                | GameStatus::DrawFiftyMove
                | GameStatus::DrawSeventyFiveMove
                | GameStatus::DrawThreefoldRepetition
                | GameStatus::DrawFivefoldRepetition
                | GameStatus::DrawByClaim(_)
                | GameStatus::DeclaredDraw => "Partida en Tablas".to_string(),
                GameStatus::InProgress => {
                    format!("Turno: {} ({})", turn_faction.display_name(), side_label)
                }
            }
        };
    }

    if let (Ok((mut icon_img, mut icon_node)), Ok(mut txt)) =
        (sel_icon_q.single_mut(), selected_q.single_mut())
    {
        if let Some(sq) = session.selected {
            if let Some(piece) = session.game.piece_at(sq) {
                let f = session.faction_for(piece.color);
                icon_img.image = sprites.get(f, piece.role);
                icon_node.display = Display::Flex;
                let guide = chess_core::Faction::piece_move_guide(piece.role);
                txt.0 = format!(
                    "{} — {} ({} jugadas)\n{}",
                    f.display_name(),
                    f.piece_title(piece.role),
                    session.legal_targets.len(),
                    guide
                );
            } else {
                icon_node.display = Display::None;
                txt.0 = String::new();
            }
        } else {
            icon_node.display = Display::None;
            txt.0 = "Haz clic en una pieza propia para ver su nombre y jugadas.".to_string();
        }
    }

    if let Ok(mut txt) = history_q.single_mut() {
        let hist = session.game.history();
        if hist.is_empty() {
            txt.0 = "Aún no hay jugadas.".to_string();
        } else {
            let mut lines = Vec::new();
            let total_pairs = hist.len().div_ceil(2);
            let start_pair = total_pairs.saturating_sub(10);
            for pair_idx in start_pair..total_pairs {
                let w = &hist[pair_idx * 2].san;
                let b = hist
                    .get(pair_idx * 2 + 1)
                    .map(|r| r.san.as_str())
                    .unwrap_or("...");
                lines.push(format!("{}. {:<8} {}", pair_idx + 1, w, b));
            }
            txt.0 = lines.join("\n");
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_hud_factions_and_captures(
    mut commands: Commands,
    session: Res<GameSession>,
    sprites: Res<PieceSprites>,
    mut side_crests_q: Query<
        (&SideBadgeCrest, &mut ImageNode),
        (Without<CapturedCrest>, Without<PromoCardIcon>),
    >,
    mut side_labels_q: Query<
        (&SideBadgeLabel, &mut Text),
        (
            Without<CapturedLabel>,
            Without<GameOverText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut cap_crests_q: Query<
        (&CapturedCrest, &mut ImageNode),
        (Without<SideBadgeCrest>, Without<PromoCardIcon>),
    >,
    mut cap_labels_q: Query<
        (&CapturedLabel, &mut Text),
        (
            Without<SideBadgeLabel>,
            Without<GameOverText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut over_banner_q: Query<&mut Node, (With<GameOverBanner>, Without<PromotionModal>)>,
    mut over_text_q: Query<
        &mut Text,
        (
            With<GameOverText>,
            Without<PromoCardLabel>,
            Without<SideBadgeLabel>,
            Without<CapturedLabel>,
        ),
    >,
    mut promo_modal_q: Query<&mut Node, (With<PromotionModal>, Without<GameOverBanner>)>,
    mut promo_icons_q: Query<
        (&PromoCardIcon, &mut ImageNode),
        (Without<SideBadgeCrest>, Without<CapturedCrest>),
    >,
    mut promo_labels_q: Query<
        (&PromoCardLabel, &mut Text),
        (
            Without<GameOverText>,
            Without<SideBadgeLabel>,
            Without<CapturedLabel>,
        ),
    >,
    cap_top_q: Query<(Entity, Option<&Children>), With<CapturedTopRow>>,
    cap_bot_q: Query<(Entity, Option<&Children>), With<CapturedBottomRow>>,
) {
    if !session.hud_dirty {
        return;
    }

    for (badge, mut img) in &mut side_crests_q {
        img.image = sprites.crest(session.faction_for(badge.0));
    }
    for (badge, mut txt) in &mut side_labels_q {
        let side_tag = match badge.0 {
            ChessColor::White => "Blancas",
            ChessColor::Black => "Negras",
        };
        txt.0 = format!(
            "{} ({})",
            session.faction_for(badge.0).display_name(),
            side_tag
        );
    }
    for (cap, mut img) in &mut cap_crests_q {
        img.image = sprites.crest(session.faction_for(cap.0));
    }
    for (cap, mut txt) in &mut cap_labels_q {
        txt.0 = format!("Capturas de {}:", session.faction_for(cap.0).display_name());
    }

    let turn_faction = session.faction_for(session.game.turn());
    let status = session.game.status();
    if let Ok(mut banner) = over_banner_q.single_mut() {
        banner.display = if status.is_over() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut txt) = over_text_q.single_mut() {
        txt.0 = match status {
            GameStatus::Checkmate { winner } => {
                let wf = session.faction_for(winner);
                format!("¡Victoria de {}!\nJaque mate.", wf.display_name())
            }
            GameStatus::Timeout { winner } => {
                let wf = session.faction_for(winner);
                format!("¡Victoria de {}!\nTiempo agotado.", wf.display_name())
            }
            GameStatus::Resigned { winner } => {
                let wf = session.faction_for(winner);
                format!("¡Victoria de {}!\nPor abandono.", wf.display_name())
            }
            GameStatus::DeclaredWin { winner } => {
                let wf = session.faction_for(winner);
                format!(
                    "¡Victoria de {}!\nResultado PGN ({}) — motivo desconocido.",
                    wf.display_name(),
                    status.pgn_result_str()
                )
            }
            GameStatus::DeclaredDraw => {
                "Tablas declaradas (1/2-1/2).\nMotivo desconocido.".to_string()
            }
            GameStatus::Stalemate => "Tablas por rey ahogado.".to_string(),
            GameStatus::DrawInsufficientMaterial => "Tablas por material insuficiente.".to_string(),
            GameStatus::DrawTimeoutInsufficientMaterial => {
                "Tablas por tiempo agotado sin material de mate.".to_string()
            }
            GameStatus::DrawFiftyMove => "Tablas por regla de 50 jugadas.".to_string(),
            GameStatus::DrawSeventyFiveMove => "Tablas automáticas por 75 jugadas.".to_string(),
            GameStatus::DrawThreefoldRepetition => "Tablas por triple repetición.".to_string(),
            GameStatus::DrawFivefoldRepetition => {
                "Tablas automáticas por quíntuple repetición.".to_string()
            }
            GameStatus::DrawByClaim(reason) => {
                format!("Tablas reclamadas ({}).", reason.label())
            }
            _ => String::new(),
        };
    }

    if let Ok(mut modal) = promo_modal_q.single_mut() {
        modal.display = if session.pending_promotion.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if session.pending_promotion.is_some() {
        for (icon, mut img) in &mut promo_icons_q {
            img.image = sprites.get(turn_faction, icon.0);
        }
        for (lbl, mut txt) in &mut promo_labels_q {
            txt.0 = turn_faction.piece_title(lbl.0).to_string();
        }
    }

    let (by_white, by_black) = session.game.captured_pieces();
    if let Ok((row_ent, children)) = cap_top_q.single() {
        if let Some(children) = children {
            for c in children.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(row_ent).with_children(|parent| {
            if by_black.is_empty() {
                parent.spawn((
                    Text::new("Sin capturas"),
                    ui_font(12.0),
                    TextColor(Color::srgb(0.55, 0.49, 0.42)),
                ));
            } else {
                for piece in by_black {
                    let f = session.faction_for(piece.color);
                    parent.spawn((
                        ImageNode::new(sprites.get(f, piece.role)),
                        Node {
                            width: px(26.0),
                            height: px(26.0),
                            ..default()
                        },
                    ));
                }
            }
        });
    }
    if let Ok((row_ent, children)) = cap_bot_q.single() {
        if let Some(children) = children {
            for c in children.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(row_ent).with_children(|parent| {
            if by_white.is_empty() {
                parent.spawn((
                    Text::new("Sin capturas"),
                    ui_font(12.0),
                    TextColor(Color::srgb(0.55, 0.49, 0.42)),
                ));
            } else {
                for piece in by_white {
                    let f = session.faction_for(piece.color);
                    parent.spawn((
                        ImageNode::new(sprites.get(f, piece.role)),
                        Node {
                            width: px(26.0),
                            height: px(26.0),
                            ..default()
                        },
                    ));
                }
            }
        });
    }
}

fn piece_style_label(style: PieceSetStyle) -> String {
    match style {
        PieceSetStyle::Originarias => "Piezas: Originarias (cambiar a Clásicas)".to_string(),
        PieceSetStyle::Clasicas => "Piezas: Clásicas (cambiar a Originarias)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::Faction;

    #[test]
    fn move_guides_cover_all_roles_and_confirm_action_tracks_timeout() {
        for faction in [
            Faction::Mapuche,
            Faction::RapaNui,
            Faction::ClasicasBlancas,
            Faction::ClasicasNegras,
        ] {
            for role in [
                Role::Pawn,
                Role::Knight,
                Role::Bishop,
                Role::Rook,
                Role::Queen,
                Role::King,
            ] {
                assert!(!faction.piece_title(role).trim().is_empty());
                assert!(!Faction::piece_move_guide(role).trim().is_empty());
            }
        }

        let mut confirm = PendingConfirmAction {
            active: Some((ConfirmActionKind::Resign, 4.0)),
        };
        if let Some((_, ref mut rem)) = confirm.active {
            *rem -= 5.0;
            if *rem <= 0.0 {
                confirm.active = None;
            }
        }
        assert!(confirm.active.is_none());
    }
}
