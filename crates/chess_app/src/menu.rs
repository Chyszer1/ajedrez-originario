use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};
use chess_core::{Color as ChessColor, Faction};

use crate::assets::PieceSprites;
use crate::state::{AppState, GameSession, MatchConfig, MenuModeChoice};
use crate::theme::ui_font;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    SelectMode(MenuModeChoice),
    SwapFactions,
    ToggleHumanColor,
    ToggleFullscreen,
    StartGame,
}

#[derive(Component)]
struct ModeButtonTag(MenuModeChoice);

#[derive(Component)]
struct MatchupLabel;

#[derive(Component)]
struct HumanSideButton;

#[derive(Component)]
struct HumanSideLabel;

#[derive(Component)]
struct FullscreenMenuLabel;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(Update, refresh_menu_ui.run_if(in_state(AppState::Menu)));
    }
}

fn setup_menu(
    mut commands: Commands,
    sprites: Res<PieceSprites>,
    config: Res<MatchConfig>,
) {
    let app_logo = sprites.app_logo();
    let mapuche_crest = sprites.crest(Faction::Mapuche);
    let rapa_crest = sprites.crest(Faction::RapaNui);
    let mapuche_king = sprites.get(Faction::Mapuche, chess_core::Role::King);
    let rapa_king = sprites.get(Faction::RapaNui, chess_core::Role::King);

    commands
        .spawn((
            Node {
                width: percent(100.0),
                height: percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14.0),
                padding: UiRect::all(px(24.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.09, 0.075, 0.068)),
            DespawnOnExit(AppState::Menu),
        ))
        .with_children(|root| {
            // Logo medallón central del juego
            root.spawn((
                ImageNode::new(app_logo),
                Node {
                    width: px(96.0),
                    height: px(96.0),
                    ..default()
                },
            ));

            // Encabezado con los dos reyes + emblemas enfrentados
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(20.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(mapuche_crest),
                    Node {
                        width: px(54.0),
                        height: px(54.0),
                        ..default()
                    },
                ));
                row.spawn((
                    ImageNode::new(mapuche_king),
                    Node {
                        width: px(80.0),
                        height: px(80.0),
                        ..default()
                    },
                ));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4.0),
                    ..default()
                })
                .with_children(|title_col| {
                    title_col.spawn((
                        Text::new("AJEDREZ ORIGINARIO"),
                        ui_font(36.0),
                        TextColor(Color::srgb(0.95, 0.85, 0.65)),
                    ));
                    title_col.spawn((
                        Text::new("Pueblos de Chile  •  Mapuche vs Rapa Nui"),
                        ui_font(17.0),
                        TextColor(Color::srgb(0.76, 0.68, 0.56)),
                    ));
                });
                row.spawn((
                    ImageNode::new(rapa_king),
                    Node {
                        width: px(80.0),
                        height: px(80.0),
                        ..default()
                    },
                ));
                row.spawn((
                    ImageNode::new(rapa_crest),
                    Node {
                        width: px(54.0),
                        height: px(54.0),
                        ..default()
                    },
                ));
            });

            // Tarjeta principal del menú
            root.spawn((
                Node {
                    width: px(590.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: px(13.0),
                    padding: UiRect::all(px(22.0)),
                    border: UiRect::all(px(2.0)),
                    border_radius: BorderRadius::all(px(14.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.11, 0.095)),
                BorderColor::all(Color::srgb(0.55, 0.40, 0.24)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("Modo de juego"),
                    ui_font(17.0),
                    TextColor(Color::srgb(0.88, 0.78, 0.62)),
                ));

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|modes| {
                    let choices = [
                        (MenuModeChoice::TwoPlayers, "2 Jugadores\n(Mismo PC)"),
                        (MenuModeChoice::VsAiBasic, "Vs IA\n(Básico)"),
                        (MenuModeChoice::VsAiMedium, "Vs IA\n(Medio)"),
                    ];
                    for (choice, label) in choices {
                        modes
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(10.0), px(12.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(2.0)),
                                    border_radius: BorderRadius::all(px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                                BorderColor::all(Color::srgb(0.35, 0.27, 0.20)),
                                MenuAction::SelectMode(choice),
                                ModeButtonTag(choice),
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new(label),
                                ui_font(15.0),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.95, 0.90, 0.82)),
                            ));
                    }
                });

                card.spawn((
                    Text::new("Enfrentamiento (Blancas mueven primero)"),
                    ui_font(16.0),
                    TextColor(Color::srgb(0.88, 0.78, 0.62)),
                ));

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new(matchup_text(&config)),
                        ui_font(16.0),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                        MatchupLabel,
                    ));
                    row.spawn((
                        Node {
                            padding: UiRect::axes(px(14.0), px(8.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.25, 0.19, 0.14)),
                        BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                        MenuAction::SwapFactions,
                    ))
                    .observe(on_menu_click)
                    .with_child((
                        Text::new("⇄ Intercambiar"),
                        ui_font(14.0),
                        TextColor(Color::srgb(0.96, 0.90, 0.78)),
                    ));
                });

                card.spawn((
                    Node {
                        padding: UiRect::axes(px(14.0), px(10.0)),
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                    BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                    MenuAction::ToggleHumanColor,
                    HumanSideButton,
                ))
                .observe(on_menu_click)
                .with_child((
                    Text::new(human_side_text(&config)),
                    ui_font(15.0),
                    TextColor(Color::srgb(0.94, 0.88, 0.78)),
                    HumanSideLabel,
                ));

                // Botón pantalla completa
                card.spawn((
                    Node {
                        padding: UiRect::axes(px(14.0), px(9.0)),
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.18, 0.15, 0.13)),
                    BorderColor::all(Color::srgb(0.45, 0.35, 0.24)),
                    MenuAction::ToggleFullscreen,
                ))
                .observe(on_menu_click)
                .with_child((
                    Text::new("Pantalla Completa (F11)"),
                    ui_font(14.0),
                    TextColor(Color::srgb(0.88, 0.82, 0.72)),
                    FullscreenMenuLabel,
                ));

                // Botón iniciar partida
                card.spawn((
                    Node {
                        margin: UiRect::top(px(4.0)),
                        padding: UiRect::axes(px(20.0), px(14.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2.0)),
                        border_radius: BorderRadius::all(px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.62, 0.39, 0.18)),
                    BorderColor::all(Color::srgb(0.90, 0.72, 0.42)),
                    MenuAction::StartGame,
                ))
                .observe(on_menu_click)
                .with_child((
                    Text::new("Comenzar Partida"),
                    ui_font(20.0),
                    TextColor(Color::WHITE),
                ));
            });
        });
}

fn on_menu_click(
    click: On<PointerClick>,
    actions: Query<&MenuAction>,
    mut config: ResMut<MatchConfig>,
    mut windows: Query<&mut Window>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        MenuAction::SelectMode(mode) => config.mode_choice = mode,
        MenuAction::SwapFactions => config.swap_factions(),
        MenuAction::ToggleHumanColor => {
            config.human_color = match config.human_color {
                ChessColor::White => ChessColor::Black,
                ChessColor::Black => ChessColor::White,
            };
        }
        MenuAction::ToggleFullscreen => {
            if let Ok(mut win) = windows.single_mut() {
                win.mode = match win.mode {
                    WindowMode::Windowed => {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    }
                    _ => WindowMode::Windowed,
                };
            }
        }
        MenuAction::StartGame => {
            commands.insert_resource(GameSession::from_config(&config));
            next_state.set(AppState::Playing);
        }
    }
}

fn refresh_menu_ui(
    config: Res<MatchConfig>,
    windows: Query<&Window>,
    mut mode_btns: Query<(&ModeButtonTag, &mut BackgroundColor, &mut BorderColor)>,
    mut matchup_q: Query<
        &mut Text,
        (
            With<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<FullscreenMenuLabel>,
        ),
    >,
    mut human_btn_q: Query<&mut Node, With<HumanSideButton>>,
    mut human_lbl_q: Query<
        &mut Text,
        (
            With<HumanSideLabel>,
            Without<MatchupLabel>,
            Without<FullscreenMenuLabel>,
        ),
    >,
    mut fs_lbl_q: Query<
        &mut Text,
        (
            With<FullscreenMenuLabel>,
            Without<MatchupLabel>,
            Without<HumanSideLabel>,
        ),
    >,
) {
    if let Ok(win) = windows.single() {
        if let Ok(mut txt) = fs_lbl_q.single_mut() {
            txt.0 = match win.mode {
                WindowMode::Windowed => "Activar Pantalla Completa (F11)".to_string(),
                _ => "Volver a Modo Ventana (F11)".to_string(),
            };
        }
    }

    if !config.is_changed() {
        return;
    }

    for (tag, mut bg, mut border) in &mut mode_btns {
        if tag.0 == config.mode_choice {
            *bg = BackgroundColor(Color::srgb(0.38, 0.25, 0.14));
            *border = BorderColor::all(Color::srgb(0.92, 0.72, 0.36));
        } else {
            *bg = BackgroundColor(Color::srgb(0.20, 0.16, 0.13));
            *border = BorderColor::all(Color::srgb(0.35, 0.27, 0.20));
        }
    }

    if let Ok(mut txt) = matchup_q.single_mut() {
        txt.0 = matchup_text(&config);
    }

    if let Ok(mut node) = human_btn_q.single_mut() {
        node.display = if config.mode_choice == MenuModeChoice::TwoPlayers {
            Display::None
        } else {
            Display::Flex
        };
    }

    if let Ok(mut txt) = human_lbl_q.single_mut() {
        txt.0 = human_side_text(&config);
    }
}

fn matchup_text(cfg: &MatchConfig) -> String {
    format!(
        "Blancas: {}   vs   Negras: {}",
        cfg.white_faction.display_name(),
        cfg.black_faction.display_name()
    )
}

fn human_side_text(cfg: &MatchConfig) -> String {
    let faction = cfg.faction_for(cfg.human_color);
    let side = match cfg.human_color {
        ChessColor::White => "Blancas (1° turno)",
        ChessColor::Black => "Negras (2° turno)",
    };
    format!("Tu bando: {} — {}  (clic para cambiar)", faction.display_name(), side)
}
