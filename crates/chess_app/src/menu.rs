use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};
use chess_core::{BOT_PROFILES, Color as ChessColor, Faction, Role, STRATEGY_CATALOG};

use crate::assets::PieceSprites;
use crate::state::{AppState, GameSession, MatchConfig, MenuModeChoice, PieceSetStyle};
use crate::theme::ui_font;
use crate::updater::{
    CURRENT_VERSION, UpdateStatus, UpdaterState, trigger_update_check, trigger_update_install,
};

#[derive(Component, Clone, Copy)]
enum MenuAction {
    SelectMode(MenuModeChoice),
    SelectPieceStyle(PieceSetStyle),
    PrevBot,
    NextBot,
    SwapFactions,
    ToggleHumanColor,
    PrevTimeControl,
    NextTimeControl,
    PrevRuleProfile,
    NextRuleProfile,
    OpenStrategies,
    ToggleFullscreen,
    CheckUpdatesNow,
    ToggleAutoCheck,
    ToggleAutoInstall,
    InstallUpdateNow,
    StartGame,
}

#[derive(Component)]
struct ModeButtonTag(MenuModeChoice);

#[derive(Component)]
struct StyleButtonTag(PieceSetStyle);

#[derive(Component)]
struct BotSelectorPanel;

#[derive(Component)]
struct BotTitleLabel;

#[derive(Component)]
struct BotMetaLabel;

#[derive(Component)]
struct BotDescLabel;

#[derive(Component)]
struct MatchupLabel;

#[derive(Component)]
struct SwapFactionsBtn;

#[derive(Component)]
struct HeaderLeftKing;

#[derive(Component)]
struct HeaderRightKing;

#[derive(Component)]
struct HumanSideButton;

#[derive(Component)]
struct HumanSideLabel;

#[derive(Component)]
struct TimeControlLabel;

#[derive(Component)]
struct RuleProfileLabel;

#[derive(Component)]
struct RuleProfileDescLabel;

#[derive(Component)]
struct FullscreenMenuLabel;

#[derive(Component)]
struct UpdateStatusLabel;

#[derive(Component)]
struct AutoCheckLabel;

#[derive(Component)]
struct AutoInstallLabel;

#[derive(Component)]
struct AutoCheckBtn;

#[derive(Component)]
struct AutoInstallBtn;

#[derive(Component)]
struct InstallUpdateBtn;

#[derive(Component)]
struct InstallUpdateLabel;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(
                Update,
                (refresh_menu_ui, sync_menu_clock_ui, sync_menu_update_ui)
                    .run_if(in_state(AppState::Menu)),
            );
    }
}

fn setup_menu(
    mut commands: Commands,
    sprites: Res<PieceSprites>,
    config: Res<MatchConfig>,
    updater: Res<UpdaterState>,
) {
    let app_logo = sprites.app_logo();
    let mapuche_crest = sprites.crest(Faction::Mapuche);
    let rapa_crest = sprites.crest(Faction::RapaNui);
    let left_king = sprites.get(config.white_faction, Role::King);
    let right_king = sprites.get(config.black_faction, Role::King);
    let classic_king = sprites.get(Faction::ClasicasBlancas, Role::King);
    let origin_king = sprites.get(Faction::Mapuche, Role::King);
    let bot = &BOT_PROFILES[config.bot_index % BOT_PROFILES.len()];

    commands
        .spawn((
            Node {
                width: percent(100.0),
                height: percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(8.0),
                padding: UiRect::all(px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.09, 0.075, 0.068)),
            DespawnOnExit(AppState::Menu),
        ))
        .with_children(|root| {
            // Logo medallón central
            root.spawn((
                ImageNode::new(app_logo),
                Node {
                    width: px(64.0),
                    height: px(64.0),
                    ..default()
                },
            ));

            // Encabezado con los dos reyes + emblemas
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(16.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(mapuche_crest),
                    Node {
                        width: px(42.0),
                        height: px(42.0),
                        ..default()
                    },
                ));
                row.spawn((
                    ImageNode::new(left_king),
                    Node {
                        width: px(64.0),
                        height: px(64.0),
                        ..default()
                    },
                    HeaderLeftKing,
                ));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(3.0),
                    ..default()
                })
                .with_children(|title_col| {
                    title_col.spawn((
                        Text::new("AJEDREZ ORIGINARIO"),
                        ui_font(32.0),
                        TextColor(Color::srgb(0.95, 0.85, 0.65)),
                    ));
                    title_col.spawn((
                        Text::new(format!(
                            "Mapuche vs Rapa Nui  •  Piezas Clásicas  •  Bots Estratégicos  •  v{CURRENT_VERSION}"
                        )),
                        ui_font(14.0),
                        TextColor(Color::srgb(0.76, 0.68, 0.56)),
                    ));
                });
                row.spawn((
                    ImageNode::new(right_king),
                    Node {
                        width: px(64.0),
                        height: px(64.0),
                        ..default()
                    },
                    HeaderRightKing,
                ));
                row.spawn((
                    ImageNode::new(rapa_crest),
                    Node {
                        width: px(42.0),
                        height: px(42.0),
                        ..default()
                    },
                ));
            });

            // Tarjeta principal del menú
            root.spawn((
                Node {
                    width: px(680.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: px(8.0),
                    padding: UiRect::all(px(15.0)),
                    border: UiRect::all(px(2.0)),
                    border_radius: BorderRadius::all(px(14.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.11, 0.095)),
                BorderColor::all(Color::srgb(0.55, 0.40, 0.24)),
            ))
            .with_children(|card| {
                // Estilo de piezas
                card.spawn((
                    Text::new("Estilo de piezas"),
                    ui_font(14.5),
                    TextColor(Color::srgb(0.88, 0.78, 0.62)),
                ));

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|styles| {
                    let style_opts = [
                        (
                            PieceSetStyle::Originarias,
                            "Originarias (Mapuche vs Rapa Nui)",
                            origin_king,
                        ),
                        (
                            PieceSetStyle::Clasicas,
                            "Clásicas (Staunton Blancas vs Negras)",
                            classic_king,
                        ),
                    ];
                    for (style, label, icon) in style_opts {
                        styles
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Row,
                                    column_gap: px(8.0),
                                    padding: UiRect::axes(px(10.0), px(8.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(2.0)),
                                    border_radius: BorderRadius::all(px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                                BorderColor::all(Color::srgb(0.35, 0.27, 0.20)),
                                MenuAction::SelectPieceStyle(style),
                                StyleButtonTag(style),
                            ))
                            .observe(on_menu_click)
                            .with_children(|btn| {
                                btn.spawn((
                                    ImageNode::new(icon),
                                    Node {
                                        width: px(30.0),
                                        height: px(30.0),
                                        ..default()
                                    },
                                ));
                                btn.spawn((
                                    Text::new(label),
                                    ui_font(13.5),
                                    TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                ));
                            });
                    }
                });

                // Modo de juego
                card.spawn((
                    Text::new("Modo de juego"),
                    ui_font(14.5),
                    TextColor(Color::srgb(0.88, 0.78, 0.62)),
                ));

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|modes| {
                    let choices = [
                        (MenuModeChoice::TwoPlayers, "2 Jugadores (Mismo PC)"),
                        (MenuModeChoice::VsBot, "1 Jugador vs Bot Estratégico"),
                    ];
                    for (choice, label) in choices {
                        modes
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(10.0), px(9.0)),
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
                                ui_font(14.0),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.95, 0.90, 0.82)),
                            ));
                    }
                });

                // Selector de perfil de Bot (calificado por dificultad)
                card.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6.0),
                        padding: UiRect::all(px(12.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                    BorderColor::all(Color::srgb(0.50, 0.37, 0.23)),
                    BotSelectorPanel,
                ))
                .with_children(|bot_box| {
                    bot_box
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(10.0),
                            ..default()
                        })
                        .with_children(|hdr| {
                            hdr.spawn((
                                Node {
                                    padding: UiRect::axes(px(12.0), px(6.0)),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.23, 0.18, 0.14)),
                                BorderColor::all(Color::srgb(0.60, 0.45, 0.28)),
                                MenuAction::PrevBot,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("◀ Anterior"),
                                ui_font(13.0),
                                TextColor(Color::srgb(0.96, 0.90, 0.80)),
                            ));

                            hdr.spawn((
                                Text::new(bot_title_text(config.bot_index, bot)),
                                ui_font(15.5),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.96, 0.86, 0.62)),
                                BotTitleLabel,
                            ));

                            hdr.spawn((
                                Node {
                                    padding: UiRect::axes(px(12.0), px(6.0)),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.23, 0.18, 0.14)),
                                BorderColor::all(Color::srgb(0.60, 0.45, 0.28)),
                                MenuAction::NextBot,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("Siguiente ▶"),
                                ui_font(13.0),
                                TextColor(Color::srgb(0.96, 0.90, 0.80)),
                            ));
                        });

                    bot_box.spawn((
                        Text::new(bot_meta_text(bot)),
                        ui_font(13.0),
                        TextColor(Color::srgb(0.76, 0.84, 0.66)),
                        BotMetaLabel,
                    ));
                    bot_box.spawn((
                        Text::new(bot.summary),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.86, 0.81, 0.74)),
                        BotDescLabel,
                    ));
                });

                // Enfrentamiento y selección de bando humano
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
                        ui_font(14.0),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                        MatchupLabel,
                    ));
                    row.spawn((
                        Node {
                            padding: UiRect::axes(px(12.0), px(6.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.25, 0.19, 0.14)),
                        BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                        MenuAction::SwapFactions,
                        SwapFactionsBtn,
                    ))
                    .observe(on_menu_click)
                    .with_child((
                        Text::new("⇄ Intercambiar"),
                        ui_font(13.0),
                        TextColor(Color::srgb(0.96, 0.90, 0.78)),
                    ));
                });

                // Fila: Selección de bando humano + Control de Tiempo (Reloj)
                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(10.0), px(7.0)),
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
                        ui_font(12.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                        HumanSideLabel,
                    ));

                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(6.0),
                            padding: UiRect::axes(px(8.0), px(5.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.18, 0.15, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                    ))
                    .with_children(|clock_row| {
                        clock_row
                            .spawn((
                                Node {
                                    padding: UiRect::axes(px(8.0), px(3.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                                BorderColor::all(Color::srgb(0.58, 0.43, 0.27)),
                                MenuAction::PrevTimeControl,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("◀"),
                                ui_font(12.0),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                            ));

                        clock_row.spawn((
                            Text::new(format!("Reloj: {}", config.time_control.label())),
                            ui_font(12.5),
                            TextLayout::justify(Justify::Center),
                            TextColor(Color::srgb(0.95, 0.88, 0.74)),
                            TimeControlLabel,
                        ));

                        clock_row
                            .spawn((
                                Node {
                                    padding: UiRect::axes(px(8.0), px(3.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                                BorderColor::all(Color::srgb(0.58, 0.43, 0.27)),
                                MenuAction::NextTimeControl,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("▶"),
                                ui_font(12.0),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                            ));
                    });
                });

                // Perfil de reglas (Casual / Entrenamiento / Competitivo FIDE)
                card.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3.0),
                        padding: UiRect::axes(px(10.0), px(6.0)),
                        border: UiRect::all(px(1.2)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.13, 0.11)),
                    BorderColor::all(Color::srgb(0.45, 0.35, 0.23)),
                ))
                .with_children(|prof_box| {
                    prof_box
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Node {
                                    padding: UiRect::axes(px(8.0), px(3.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                                BorderColor::all(Color::srgb(0.58, 0.43, 0.27)),
                                MenuAction::PrevRuleProfile,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("◀"),
                                ui_font(12.0),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                            ));

                            row.spawn((
                                Text::new(format!("Reglas: {}", config.rule_profile.label())),
                                ui_font(13.0),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.96, 0.88, 0.68)),
                                RuleProfileLabel,
                            ));

                            row.spawn((
                                Node {
                                    padding: UiRect::axes(px(8.0), px(3.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                                BorderColor::all(Color::srgb(0.58, 0.43, 0.27)),
                                MenuAction::NextRuleProfile,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new("▶"),
                                ui_font(12.0),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                            ));
                        });

                    prof_box.spawn((
                        Text::new(config.rule_profile.description()),
                        ui_font(11.0),
                        TextColor(Color::srgb(0.79, 0.74, 0.65)),
                        RuleProfileDescLabel,
                    ));
                });

                // Fila utilitaria: Biblioteca de Estrategias + Pantalla Completa
                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(12.0), px(8.0)),
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.18, 0.15, 0.13)),
                        BorderColor::all(Color::srgb(0.55, 0.43, 0.28)),
                        MenuAction::OpenStrategies,
                    ))
                    .observe(on_menu_click)
                    .with_child((
                        Text::new(format!("Biblioteca de Estrategias ({})", STRATEGY_CATALOG.len())),
                        ui_font(13.5),
                        TextColor(Color::srgb(0.95, 0.87, 0.70)),
                    ));

                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            padding: UiRect::axes(px(12.0), px(8.0)),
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
                        ui_font(13.5),
                        TextColor(Color::srgb(0.88, 0.82, 0.72)),
                        FullscreenMenuLabel,
                    ));
                });

                // Panel de actualizaciones desde GitHub
                card.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6.0),
                        padding: UiRect::all(px(9.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                    BorderColor::all(Color::srgb(0.38, 0.29, 0.20)),
                ))
                .with_children(|upd| {
                    upd.spawn((
                        Text::new(updater.status_line()),
                        ui_font(12.5),
                        TextColor(Color::srgb(0.90, 0.84, 0.72)),
                        UpdateStatusLabel,
                    ));
                    upd.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(7.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                padding: UiRect::axes(px(10.0), px(5.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.2)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                            BorderColor::all(Color::srgb(0.56, 0.43, 0.27)),
                            MenuAction::CheckUpdatesNow,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new("Buscar actualizaciones"),
                            ui_font(12.0),
                            TextColor(Color::srgb(0.95, 0.89, 0.78)),
                        ));

                        let check_on = updater.prefs.auto_check_on_startup;
                        row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(8.0), px(5.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.2)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(if check_on {
                                Color::srgb(0.20, 0.29, 0.19)
                            } else {
                                Color::srgb(0.18, 0.15, 0.13)
                            }),
                            BorderColor::all(if check_on {
                                Color::srgb(0.46, 0.72, 0.42)
                            } else {
                                Color::srgb(0.38, 0.30, 0.22)
                            }),
                            MenuAction::ToggleAutoCheck,
                            AutoCheckBtn,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new(auto_check_text(check_on)),
                            ui_font(12.0),
                            TextColor(Color::srgb(0.92, 0.90, 0.82)),
                            AutoCheckLabel,
                        ));

                        let auto_on = updater.prefs.auto_install;
                        row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(8.0), px(5.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.2)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(if auto_on {
                                Color::srgb(0.20, 0.29, 0.19)
                            } else {
                                Color::srgb(0.18, 0.15, 0.13)
                            }),
                            BorderColor::all(if auto_on {
                                Color::srgb(0.46, 0.72, 0.42)
                            } else {
                                Color::srgb(0.38, 0.30, 0.22)
                            }),
                            MenuAction::ToggleAutoInstall,
                            AutoInstallBtn,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new(auto_install_text(auto_on)),
                            ui_font(12.0),
                            TextColor(Color::srgb(0.92, 0.90, 0.82)),
                            AutoInstallLabel,
                        ));

                        row.spawn((
                            Node {
                                display: Display::None,
                                padding: UiRect::axes(px(10.0), px(5.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.16, 0.45, 0.28)),
                            BorderColor::all(Color::srgb(0.42, 0.86, 0.56)),
                            MenuAction::InstallUpdateNow,
                            InstallUpdateBtn,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new("Actualizar ahora"),
                            ui_font(12.0),
                            TextColor(Color::WHITE),
                            InstallUpdateLabel,
                        ));
                    });
                });

                // Botón iniciar partida
                card.spawn((
                    Node {
                        margin: UiRect::top(px(2.0)),
                        padding: UiRect::axes(px(20.0), px(11.0)),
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
                    ui_font(19.0),
                    TextColor(Color::WHITE),
                ));
            });
        });
}

fn on_menu_click(
    click: On<PointerClick>,
    actions: Query<&MenuAction>,
    mut config: ResMut<MatchConfig>,
    mut updater: ResMut<UpdaterState>,
    mut windows: Query<&mut Window>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        MenuAction::SelectMode(mode) => config.mode_choice = mode,
        MenuAction::SelectPieceStyle(style) => config.set_piece_style(style),
        MenuAction::PrevBot => config.cycle_bot(-1),
        MenuAction::NextBot => config.cycle_bot(1),
        MenuAction::SwapFactions => {
            if config.piece_style == PieceSetStyle::Originarias {
                config.swap_factions();
            }
        }
        MenuAction::ToggleHumanColor => {
            config.human_color = match config.human_color {
                ChessColor::White => ChessColor::Black,
                ChessColor::Black => ChessColor::White,
            };
        }
        MenuAction::PrevTimeControl => config.cycle_time_control(-1),
        MenuAction::NextTimeControl => config.cycle_time_control(1),
        MenuAction::PrevRuleProfile => config.cycle_rule_profile(-1),
        MenuAction::NextRuleProfile => config.cycle_rule_profile(1),
        MenuAction::OpenStrategies => {
            next_state.set(AppState::Strategies);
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
        MenuAction::CheckUpdatesNow => {
            trigger_update_check(&mut commands, &mut updater);
        }
        MenuAction::ToggleAutoCheck => {
            updater.toggle_auto_check();
        }
        MenuAction::ToggleAutoInstall => {
            updater.toggle_auto_install();
            if updater.prefs.auto_install
                && let Some(info) = updater.available_release().cloned()
            {
                trigger_update_install(&mut commands, &mut updater, info);
            }
        }
        MenuAction::InstallUpdateNow => {
            if let Some(info) = updater.available_release().cloned() {
                trigger_update_install(&mut commands, &mut updater, info);
            }
        }
        MenuAction::StartGame => {
            commands.insert_resource(GameSession::from_config(&config));
            next_state.set(AppState::Playing);
        }
    }
}

fn sync_menu_clock_ui(
    config: Res<MatchConfig>,
    mut clock_q: Query<
        &mut Text,
        (
            With<TimeControlLabel>,
            Without<RuleProfileLabel>,
            Without<RuleProfileDescLabel>,
        ),
    >,
    mut prof_q: Query<
        &mut Text,
        (
            With<RuleProfileLabel>,
            Without<TimeControlLabel>,
            Without<RuleProfileDescLabel>,
        ),
    >,
    mut desc_q: Query<
        &mut Text,
        (
            With<RuleProfileDescLabel>,
            Without<TimeControlLabel>,
            Without<RuleProfileLabel>,
        ),
    >,
) {
    if !config.is_changed() {
        return;
    }
    if let Ok(mut txt) = clock_q.single_mut() {
        txt.0 = format!("Reloj: {}", config.time_control.label());
    }
    if let Ok(mut txt) = prof_q.single_mut() {
        txt.0 = format!("Reglas: {}", config.rule_profile.label());
    }
    if let Ok(mut txt) = desc_q.single_mut() {
        txt.0 = config.rule_profile.description().to_string();
    }
}

fn auto_check_text(on: bool) -> &'static str {
    if on {
        "Al iniciar: Sí"
    } else {
        "Al iniciar: No"
    }
}

fn auto_install_text(on: bool) -> &'static str {
    if on {
        "Auto-actualizar: Sí"
    } else {
        "Auto-actualizar: No"
    }
}

#[allow(clippy::type_complexity)]
fn sync_menu_update_ui(
    updater: Res<UpdaterState>,
    mut texts: ParamSet<(
        Query<&mut Text, With<UpdateStatusLabel>>,
        Query<&mut Text, With<AutoCheckLabel>>,
        Query<&mut Text, With<AutoInstallLabel>>,
        Query<&mut Text, With<InstallUpdateLabel>>,
    )>,
    mut check_btn_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (With<AutoCheckBtn>, Without<AutoInstallBtn>),
    >,
    mut auto_btn_q: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (With<AutoInstallBtn>, Without<AutoCheckBtn>),
    >,
    mut install_btn_q: Query<&mut Node, With<InstallUpdateBtn>>,
) {
    if !updater.is_changed() {
        return;
    }

    if let Ok(mut txt) = texts.p0().single_mut() {
        txt.0 = updater.status_line();
    }
    if let Ok(mut txt) = texts.p1().single_mut() {
        txt.0 = auto_check_text(updater.prefs.auto_check_on_startup).to_string();
    }
    if let Ok(mut txt) = texts.p2().single_mut() {
        txt.0 = auto_install_text(updater.prefs.auto_install).to_string();
    }

    let toggle_colors = |on: bool| -> (BackgroundColor, BorderColor) {
        if on {
            (
                BackgroundColor(Color::srgb(0.20, 0.29, 0.19)),
                BorderColor::all(Color::srgb(0.46, 0.72, 0.42)),
            )
        } else {
            (
                BackgroundColor(Color::srgb(0.18, 0.15, 0.13)),
                BorderColor::all(Color::srgb(0.38, 0.30, 0.22)),
            )
        }
    };

    if let Ok((mut bg, mut bd)) = check_btn_q.single_mut() {
        let (nbg, nbd) = toggle_colors(updater.prefs.auto_check_on_startup);
        *bg = nbg;
        *bd = nbd;
    }
    if let Ok((mut bg, mut bd)) = auto_btn_q.single_mut() {
        let (nbg, nbd) = toggle_colors(updater.prefs.auto_install);
        *bg = nbg;
        *bd = nbd;
    }

    let avail_tag = match &updater.status {
        UpdateStatus::Available(info) => Some(info.tag_name.clone()),
        _ => None,
    };
    if let Ok(mut node) = install_btn_q.single_mut() {
        node.display = if avail_tag.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some(tag) = avail_tag
        && let Ok(mut txt) = texts.p3().single_mut()
    {
        txt.0 = format!("Actualizar a {tag}");
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn refresh_menu_ui(
    config: Res<MatchConfig>,
    sprites: Res<PieceSprites>,
    windows: Query<&Window>,
    mut mode_btns: Query<
        (&ModeButtonTag, &mut BackgroundColor, &mut BorderColor),
        Without<StyleButtonTag>,
    >,
    mut style_btns: Query<
        (&StyleButtonTag, &mut BackgroundColor, &mut BorderColor),
        Without<ModeButtonTag>,
    >,
    mut bot_panel_q: Query<
        &mut Node,
        (
            With<BotSelectorPanel>,
            Without<SwapFactionsBtn>,
            Without<HumanSideButton>,
        ),
    >,
    mut bot_title_q: Query<
        &mut Text,
        (
            With<BotTitleLabel>,
            Without<BotMetaLabel>,
            Without<BotDescLabel>,
            Without<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<FullscreenMenuLabel>,
        ),
    >,
    mut bot_meta_q: Query<
        &mut Text,
        (
            With<BotMetaLabel>,
            Without<BotTitleLabel>,
            Without<BotDescLabel>,
            Without<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<FullscreenMenuLabel>,
        ),
    >,
    mut bot_desc_q: Query<
        &mut Text,
        (
            With<BotDescLabel>,
            Without<BotTitleLabel>,
            Without<BotMetaLabel>,
            Without<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<FullscreenMenuLabel>,
        ),
    >,
    mut left_king_q: Query<&mut ImageNode, (With<HeaderLeftKing>, Without<HeaderRightKing>)>,
    mut right_king_q: Query<&mut ImageNode, (With<HeaderRightKing>, Without<HeaderLeftKing>)>,
    mut swap_btn_q: Query<
        &mut Node,
        (
            With<SwapFactionsBtn>,
            Without<HumanSideButton>,
            Without<BotSelectorPanel>,
        ),
    >,
    mut matchup_q: Query<
        &mut Text,
        (
            With<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<FullscreenMenuLabel>,
            Without<BotTitleLabel>,
            Without<BotMetaLabel>,
            Without<BotDescLabel>,
        ),
    >,
    mut human_btn_q: Query<
        &mut Node,
        (
            With<HumanSideButton>,
            Without<SwapFactionsBtn>,
            Without<BotSelectorPanel>,
        ),
    >,
    mut human_lbl_q: Query<
        &mut Text,
        (
            With<HumanSideLabel>,
            Without<MatchupLabel>,
            Without<FullscreenMenuLabel>,
            Without<BotTitleLabel>,
            Without<BotMetaLabel>,
            Without<BotDescLabel>,
        ),
    >,
    mut fs_lbl_q: Query<
        &mut Text,
        (
            With<FullscreenMenuLabel>,
            Without<MatchupLabel>,
            Without<HumanSideLabel>,
            Without<BotTitleLabel>,
            Without<BotMetaLabel>,
            Without<BotDescLabel>,
        ),
    >,
) {
    if let Ok(win) = windows.single()
        && let Ok(mut txt) = fs_lbl_q.single_mut()
    {
        txt.0 = match win.mode {
            WindowMode::Windowed => "Pantalla Completa (F11)".to_string(),
            _ => "Modo Ventana (F11)".to_string(),
        };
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

    for (tag, mut bg, mut border) in &mut style_btns {
        if tag.0 == config.piece_style {
            *bg = BackgroundColor(Color::srgb(0.38, 0.25, 0.14));
            *border = BorderColor::all(Color::srgb(0.92, 0.72, 0.36));
        } else {
            *bg = BackgroundColor(Color::srgb(0.20, 0.16, 0.13));
            *border = BorderColor::all(Color::srgb(0.35, 0.27, 0.20));
        }
    }

    let is_vs_bot = config.mode_choice == MenuModeChoice::VsBot;
    if let Ok(mut node) = bot_panel_q.single_mut() {
        node.display = if is_vs_bot {
            Display::Flex
        } else {
            Display::None
        };
    }

    let bot = &BOT_PROFILES[config.bot_index % BOT_PROFILES.len()];
    if let Ok(mut txt) = bot_title_q.single_mut() {
        txt.0 = bot_title_text(config.bot_index, bot);
    }
    if let Ok(mut txt) = bot_meta_q.single_mut() {
        txt.0 = bot_meta_text(bot);
    }
    if let Ok(mut txt) = bot_desc_q.single_mut() {
        txt.0 = bot.summary.to_string();
    }

    if let Ok(mut img) = left_king_q.single_mut() {
        img.image = sprites.get(config.white_faction, Role::King);
    }
    if let Ok(mut img) = right_king_q.single_mut() {
        img.image = sprites.get(config.black_faction, Role::King);
    }
    if let Ok(mut node) = swap_btn_q.single_mut() {
        node.display = if config.piece_style == PieceSetStyle::Originarias {
            Display::Flex
        } else {
            Display::None
        };
    }

    if let Ok(mut txt) = matchup_q.single_mut() {
        txt.0 = matchup_text(&config);
    }

    if let Ok(mut node) = human_btn_q.single_mut() {
        node.display = if is_vs_bot {
            Display::Flex
        } else {
            Display::None
        };
    }

    if let Ok(mut txt) = human_lbl_q.single_mut() {
        txt.0 = human_side_text(&config);
    }
}

fn bot_title_text(idx: usize, bot: &chess_core::BotProfile) -> String {
    format!(
        "Bot {}/{}: {}   {}",
        idx + 1,
        BOT_PROFILES.len(),
        bot.name,
        bot.rating.stars()
    )
}

fn bot_meta_text(bot: &chess_core::BotProfile) -> String {
    format!(
        "Dificultad: {} (~{} Elo)  •  {}  •  {}",
        bot.rating.label(),
        bot.estimated_elo,
        bot.school.display_name(),
        bot.style.display_name()
    )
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
    format!(
        "Tu bando: {} — {}  (clic para cambiar)",
        faction.display_name(),
        side
    )
}
