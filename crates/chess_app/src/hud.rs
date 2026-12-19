use bevy::prelude::*;
use chess_core::{Color as ChessColor, GameMode, GameStatus, Role};

use crate::assets::PieceSprites;
use crate::state::{AppState, GameSession};

#[derive(Component, Clone, Copy)]
enum HudAction {
    Undo,
    Restart,
    BackToMenu,
    Promote(Role),
}

#[derive(Component)]
struct TurnBannerText;

#[derive(Component)]
struct SelectedPieceText;

#[derive(Component)]
struct HistoryText;

#[derive(Component)]
struct CapturedTopRow;

#[derive(Component)]
struct CapturedBottomRow;

#[derive(Component)]
struct PromotionModal;

#[derive(Component)]
struct PromoCardIcon(Role);

#[derive(Component)]
struct PromoCardLabel(Role);

#[derive(Component)]
struct GameOverBanner;

#[derive(Component)]
struct GameOverText;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), setup_hud)
            .add_systems(Update, sync_hud.run_if(in_state(AppState::Playing)));
    }
}

fn setup_hud(mut commands: Commands, session: Res<GameSession>, sprites: Res<PieceSprites>) {
    let mode_label = match session.mode {
        GameMode::LocalTwoPlayer => "Modo: 2 Jugadores (Local)".to_string(),
        GameMode::VsAi { difficulty, .. } => {
            format!("Modo: Contra IA ({})", difficulty.display_name())
        }
    };

    // Contenedor anclado a la derecha para el panel lateral
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(20.0),
                top: px(20.0),
                bottom: px(20.0),
                width: px(370.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(12.0),
                padding: UiRect::all(px(18.0)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.13, 0.105, 0.092)),
            BorderColor::all(Color::srgb(0.45, 0.33, 0.21)),
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("AJEDREZ ORIGINARIO"),
                TextFont::from_font_size(22.0),
                TextColor(Color::srgb(0.95, 0.85, 0.65)),
            ));
            panel.spawn((
                Text::new(mode_label),
                TextFont::from_font_size(14.0),
                TextColor(Color::srgb(0.75, 0.68, 0.58)),
            ));

            // Turno / Estado
            panel
                .spawn((
                    Node {
                        padding: UiRect::all(px(12.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                    BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                ))
                .with_child((
                    Text::new(""),
                    TextFont::from_font_size(16.0),
                    TextColor(Color::srgb(0.98, 0.94, 0.86)),
                    TurnBannerText,
                ));

            // Pieza seleccionada (nombre cultural)
            panel.spawn((
                Text::new("Selecciona una pieza para ver su nombre y jugadas."),
                TextFont::from_font_size(13.5),
                TextColor(Color::srgb(0.84, 0.78, 0.68)),
                SelectedPieceText,
            ));

            // Capturas
            panel.spawn((
                Text::new("Capturas de Negras:"),
                TextFont::from_font_size(13.0),
                TextColor(Color::srgb(0.74, 0.66, 0.56)),
            ));
            panel.spawn((
                Node {
                    min_height: px(28.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(4.0),
                    row_gap: px(4.0),
                    ..default()
                },
                CapturedTopRow,
            ));

            panel.spawn((
                Text::new("Capturas de Blancas:"),
                TextFont::from_font_size(13.0),
                TextColor(Color::srgb(0.74, 0.66, 0.56)),
            ));
            panel.spawn((
                Node {
                    min_height: px(28.0),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(4.0),
                    row_gap: px(4.0),
                    ..default()
                },
                CapturedBottomRow,
            ));

            // Historial
            panel.spawn((
                Text::new("Últimas jugadas"),
                TextFont::from_font_size(14.0),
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
                    Text::new("—"),
                    TextFont::from_font_size(14.0),
                    TextColor(Color::srgb(0.85, 0.80, 0.72)),
                    HistoryText,
                ));

            // Banner de fin de partida (oculto mientras se juega)
            panel
                .spawn((
                    Node {
                        display: Display::None,
                        padding: UiRect::all(px(12.0)),
                        border: UiRect::all(px(2.0)),
                        border_radius: BorderRadius::all(px(8.0)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.36, 0.22, 0.10)),
                    BorderColor::all(Color::srgb(0.95, 0.78, 0.36)),
                    GameOverBanner,
                ))
                .with_child((
                    Text::new(""),
                    TextFont::from_font_size(16.0),
                    TextLayout::justify(Justify::Center),
                    TextColor(Color::WHITE),
                    GameOverText,
                ));

            // Botones de acción
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    let buttons = [
                        (HudAction::Undo, "Deshacer"),
                        (HudAction::Restart, "Reiniciar"),
                        (HudAction::BackToMenu, "Menú"),
                    ];
                    for (action, label) in buttons {
                        row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(8.0), px(10.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.18, 0.14)),
                            BorderColor::all(Color::srgb(0.58, 0.43, 0.26)),
                            action,
                        ))
                        .observe(on_hud_click)
                        .with_child((
                            Text::new(label),
                            TextFont::from_font_size(14.0),
                            TextColor(Color::srgb(0.96, 0.90, 0.80)),
                        ));
                    }
                });
        });

    // Modal de promoción de peón (centrado sobre la pantalla, oculto por defecto)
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
                        TextFont::from_font_size(20.0),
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
                                let faction = session.faction_for(session.game.turn());
                                cards
                                    .spawn((
                                        Node {
                                            width: px(118.0),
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
                                            ImageNode::new(sprites.get(faction, role)),
                                            Node {
                                                width: px(64.0),
                                                height: px(64.0),
                                                ..default()
                                            },
                                            PromoCardIcon(role),
                                        ));
                                        card.spawn((
                                            Text::new(faction.piece_title(role)),
                                            TextFont::from_font_size(12.5),
                                            TextLayout::justify(Justify::Center),
                                            TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                            PromoCardLabel(role),
                                        ));
                                    });
                            }
                        });
                });
        });
}

fn on_hud_click(
    click: On<PointerClick>,
    actions: Query<&HudAction>,
    mut session: ResMut<GameSession>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        HudAction::Undo => {
            if session.ai_thinking {
                return;
            }
            match session.mode {
                GameMode::LocalTwoPlayer => {
                    session.game.undo();
                }
                GameMode::VsAi { human_color, .. } => {
                    // Retroceder hasta volver al turno humano
                    session.game.undo();
                    if session.game.turn() != human_color {
                        session.game.undo();
                    }
                }
            }
            session.selected = None;
            session.legal_targets.clear();
            session.pending_promotion = None;
            session.board_dirty = true;
            session.hud_dirty = true;
        }
        HudAction::Restart => {
            session.reset();
        }
        HudAction::BackToMenu => {
            next_state.set(AppState::Menu);
        }
        HudAction::Promote(role) => {
            if let Some((from, to)) = session.pending_promotion.take() {
                let _ = session.game.try_make_move(from, to, Some(role));
                session.selected = None;
                session.legal_targets.clear();
                session.board_dirty = true;
                session.hud_dirty = true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_hud(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    sprites: Res<PieceSprites>,
    mut turn_q: Query<
        &mut Text,
        (
            With<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<GameOverText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut selected_q: Query<
        &mut Text,
        (
            With<SelectedPieceText>,
            Without<TurnBannerText>,
            Without<HistoryText>,
            Without<GameOverText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut history_q: Query<
        &mut Text,
        (
            With<HistoryText>,
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<GameOverText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut over_banner_q: Query<&mut Node, (With<GameOverBanner>, Without<PromotionModal>)>,
    mut over_text_q: Query<
        &mut Text,
        (
            With<GameOverText>,
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<PromoCardLabel>,
        ),
    >,
    mut promo_modal_q: Query<&mut Node, (With<PromotionModal>, Without<GameOverBanner>)>,
    mut promo_icons_q: Query<(&PromoCardIcon, &mut ImageNode)>,
    mut promo_labels_q: Query<
        (&PromoCardLabel, &mut Text),
        (
            Without<TurnBannerText>,
            Without<SelectedPieceText>,
            Without<HistoryText>,
            Without<GameOverText>,
        ),
    >,
    cap_top_q: Query<(Entity, Option<&Children>), With<CapturedTopRow>>,
    cap_bot_q: Query<(Entity, Option<&Children>), With<CapturedBottomRow>>,
) {
    if !session.hud_dirty {
        return;
    }
    session.hud_dirty = false;

    let turn = session.game.turn();
    let turn_faction = session.faction_for(turn);
    let side_label = match turn {
        ChessColor::White => "Blancas",
        ChessColor::Black => "Negras",
    };

    if let Ok(mut txt) = turn_q.single_mut() {
        txt.0 = if session.ai_thinking {
            format!("Pensando IA: {} ({})...", turn_faction.display_name(), side_label)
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
                GameStatus::Stalemate
                | GameStatus::DrawInsufficientMaterial
                | GameStatus::DrawFiftyMove
                | GameStatus::DrawThreefoldRepetition => "Partida en Tablas".to_string(),
                GameStatus::InProgress => {
                    format!("Turno: {} ({})", turn_faction.display_name(), side_label)
                }
            }
        };
    }

    if let Ok(mut txt) = selected_q.single_mut() {
        txt.0 = if let Some(sq) = session.selected {
            if let Some(piece) = session.game.piece_at(sq) {
                let f = session.faction_for(piece.color);
                format!(
                    "Seleccionada: {} — {} ({} jugadas)",
                    f.display_name(),
                    f.piece_title(piece.role),
                    session.legal_targets.len()
                )
            } else {
                String::new()
            }
        } else {
            "Haz clic en una pieza propia para ver sus jugadas.".to_string()
        };
    }

    if let Ok(mut txt) = history_q.single_mut() {
        let hist = session.game.history();
        if hist.is_empty() {
            txt.0 = "Aún no hay jugadas.".to_string();
        } else {
            let mut lines = Vec::new();
            let total_pairs = (hist.len() + 1) / 2;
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

    // Actualizar modal de fin de partida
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
            GameStatus::Stalemate => "Tablas por rey ahogado.".to_string(),
            GameStatus::DrawInsufficientMaterial => "Tablas por material insuficiente.".to_string(),
            GameStatus::DrawFiftyMove => "Tablas por regla de 50 jugadas.".to_string(),
            GameStatus::DrawThreefoldRepetition => "Tablas por triple repetición.".to_string(),
            _ => String::new(),
        };
    }

    // Actualizar modal de promoción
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

    // Actualizar bandejas de piezas capturadas
    let (by_white, by_black) = session.game.captured_pieces();
    if let Ok((row_ent, children)) = cap_top_q.single() {
        if let Some(children) = children {
            for c in children.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(row_ent).with_children(|parent| {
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
        });
    }
    if let Ok((row_ent, children)) = cap_bot_q.single() {
        if let Some(children) = children {
            for c in children.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(row_ent).with_children(|parent| {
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
        });
    }
}
