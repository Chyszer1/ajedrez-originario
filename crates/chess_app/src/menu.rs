use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};
use chess_core::{BOT_PROFILES, ChessGame, Color as ChessColor, Faction, Role, STRATEGY_CATALOG};

use crate::assets::PieceSprites;
use crate::hud::copy_text_to_windows_clipboard;
use crate::persistence::{
    PersistenceState, app_data_dir, delete_history_entry_db, format_diagnostics_report,
    open_folder_in_explorer, read_windows_clipboard_text, reload_persistence_cache,
    toggle_favorite_db,
};
use crate::prefs::UserPreferences;
use crate::sound::SoundSettings;
use crate::state::{
    AppState, GameSession, MatchConfig, MenuModeChoice, PieceSetStyle, ReviewSession,
};
use crate::theme::{scaled_font, set_text_if_changed};
use crate::updater::{
    CURRENT_VERSION, UpdateStatus, UpdaterState, trigger_update_check, trigger_update_install,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MenuTab {
    #[default]
    QuickPlay,
    Customize,
    SavedGames,
    Options,
}

#[derive(Resource, Default)]
struct MenuUiState {
    active_tab: MenuTab,
    rebuild_requested: bool,
}

#[derive(Component)]
struct MenuRootNode;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    SelectTab(MenuTab),
    QuickStartVsBot,
    QuickStartTwoPlayers,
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
    CycleTextScale,
    CycleVolume,
    ToggleReduceMotion,
    CheckUpdatesNow,
    ToggleAutoCheck,
    ToggleAutoInstall,
    InstallUpdateNow,
    ResumeActiveGame,
    ImportClipboard,
    ImportLatestPgn,
    OpenPgnFolder,
    OpenDataFolder,
    ToggleHistoryFav(i64),
    LoadHistoryPlay(i64),
    LoadHistoryReview(i64),
    DeleteHistory(i64),
    ToggleFavoritesFilter,
    PrevHistoryPage,
    NextHistoryPage,
    CopyDiagnostics,
    StartGame,
}

#[derive(Component)]
struct TabButtonTag(MenuTab);

#[derive(Component)]
struct TabPanelTag(MenuTab);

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
struct QuickSummaryLabel;

#[derive(Component)]
struct TextScaleLabel;

#[derive(Component)]
struct VolumeLabel;

#[derive(Component)]
struct ReduceMotionLabel;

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
        app.init_resource::<MenuUiState>()
            .add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(
                Update,
                (
                    handle_menu_keyboard,
                    rebuild_menu_if_needed,
                    refresh_menu_tabs,
                    refresh_menu_config,
                    sync_menu_clock_ui,
                    sync_menu_prefs_ui,
                    sync_menu_update_ui,
                )
                    .chain()
                    .run_if(in_state(AppState::Menu)),
            );
    }
}

fn handle_menu_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    config: Res<MatchConfig>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        commands.insert_resource(GameSession::from_config(&config));
        next_state.set(AppState::Playing);
    }
}

fn rebuild_menu_if_needed(
    mut commands: Commands,
    mut ui_state: ResMut<MenuUiState>,
    root_q: Query<Entity, With<MenuRootNode>>,
    sprites: Res<PieceSprites>,
    config: Res<MatchConfig>,
    updater: Res<UpdaterState>,
    prefs: Res<UserPreferences>,
    persistence: Res<PersistenceState>,
) {
    if !ui_state.rebuild_requested && !persistence.is_changed() {
        return;
    }
    ui_state.rebuild_requested = false;
    for ent in &root_q {
        commands.entity(ent).despawn();
    }
    spawn_menu_tree(
        &mut commands,
        &sprites,
        &config,
        &updater,
        &prefs,
        &persistence,
        &ui_state,
    );
}

fn setup_menu(
    mut commands: Commands,
    sprites: Res<PieceSprites>,
    config: Res<MatchConfig>,
    updater: Res<UpdaterState>,
    prefs: Res<UserPreferences>,
    persistence: Res<PersistenceState>,
    ui_state: Res<MenuUiState>,
) {
    spawn_menu_tree(
        &mut commands,
        &sprites,
        &config,
        &updater,
        &prefs,
        &persistence,
        &ui_state,
    );
}

fn spawn_menu_tree(
    commands: &mut Commands,
    sprites: &PieceSprites,
    config: &MatchConfig,
    updater: &UpdaterState,
    prefs: &UserPreferences,
    persistence: &PersistenceState,
    ui_state: &MenuUiState,
) {
    let ts = prefs.text_scale;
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
                row_gap: px(10.0),
                padding: UiRect::all(px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.09, 0.075, 0.068)),
            MenuRootNode,
            DespawnOnExit(AppState::Menu),
        ))
        .with_children(|root| {
            // Logo medallón + encabezado
            root.spawn((
                ImageNode::new(app_logo),
                Node {
                    width: px(60.0),
                    height: px(60.0),
                    ..default()
                },
            ));

            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(14.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(mapuche_crest),
                    Node {
                        width: px(40.0),
                        height: px(40.0),
                        ..default()
                    },
                ));
                row.spawn((
                    ImageNode::new(left_king),
                    Node {
                        width: px(58.0),
                        height: px(58.0),
                        ..default()
                    },
                    HeaderLeftKing,
                ));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2.0),
                    ..default()
                })
                .with_children(|title_col| {
                    title_col.spawn((
                        Text::new("AJEDREZ ORIGINARIO"),
                        scaled_font(30.0, ts),
                        TextColor(Color::srgb(0.95, 0.85, 0.65)),
                    ));
                    title_col.spawn((
                        Text::new(format!(
                            "Mapuche vs Rapa Nui  •  Piezas Clásicas  •  Bots Estratégicos  •  v{CURRENT_VERSION}"
                        )),
                        scaled_font(13.0, ts),
                        TextColor(Color::srgb(0.76, 0.68, 0.56)),
                    ));
                });
                row.spawn((
                    ImageNode::new(right_king),
                    Node {
                        width: px(58.0),
                        height: px(58.0),
                        ..default()
                    },
                    HeaderRightKing,
                ));
                row.spawn((
                    ImageNode::new(rapa_crest),
                    Node {
                        width: px(40.0),
                        height: px(40.0),
                        ..default()
                    },
                ));
            });

            // Tarjeta principal con 4 pestañas limpias
            root.spawn((
                Node {
                    width: px(710.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: px(10.0),
                    padding: UiRect::all(px(16.0)),
                    border: UiRect::all(px(2.0)),
                    border_radius: BorderRadius::all(px(14.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.11, 0.095)),
                BorderColor::all(Color::srgb(0.55, 0.40, 0.24)),
            ))
            .with_children(|card| {
                // Barra de pestañas
                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8.0),
                    ..default()
                })
                .with_children(|tabs| {
                    let saved_lbl = if persistence.active_game.is_some() {
                        "Partidas (1 activa)"
                    } else {
                        "Partidas"
                    };
                    let tab_items = [
                        (MenuTab::QuickPlay, "Partida Rápida"),
                        (MenuTab::Customize, "Personalizar"),
                        (MenuTab::SavedGames, saved_lbl),
                        (MenuTab::Options, "Opciones"),
                    ];
                    for (tab, label) in tab_items {
                        let active = ui_state.active_tab == tab;
                        tabs.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(10.0), px(8.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(if active {
                                Color::srgb(0.42, 0.27, 0.14)
                            } else {
                                Color::srgb(0.19, 0.15, 0.12)
                            }),
                            BorderColor::all(if active {
                                Color::srgb(0.92, 0.72, 0.36)
                            } else {
                                Color::srgb(0.36, 0.28, 0.20)
                            }),
                            MenuAction::SelectTab(tab),
                            TabButtonTag(tab),
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new(label),
                            scaled_font(13.5, ts),
                            TextColor(Color::srgb(0.96, 0.91, 0.82)),
                        ));
                    }
                });

                // ---------------------------------------------------------
                // PESTAÑA 1: PARTIDA RÁPIDA (1 clic, clara y compacta)
                // ---------------------------------------------------------
                card.spawn((
                    Node {
                        display: if ui_state.active_tab == MenuTab::QuickPlay {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10.0),
                        ..default()
                    },
                    TabPanelTag(MenuTab::QuickPlay),
                ))
                .with_children(|qp| {
                    qp.spawn((
                        Text::new(quick_summary_text(config)),
                        scaled_font(13.5, ts),
                        TextColor(Color::srgb(0.86, 0.80, 0.70)),
                        QuickSummaryLabel,
                    ));

                    qp.spawn((
                        Node {
                            padding: UiRect::axes(px(18.0), px(14.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2.0)),
                            border_radius: BorderRadius::all(px(10.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.62, 0.39, 0.18)),
                        BorderColor::all(Color::srgb(0.94, 0.76, 0.44)),
                        MenuAction::QuickStartVsBot,
                    ))
                    .observe(on_menu_click)
                    .with_child((
                        Text::new("▶  Partida Rápida vs Bot (Enter)"),
                        scaled_font(18.0, ts),
                        TextColor(Color::WHITE),
                    ));

                    qp.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(12.0), px(10.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
                            BorderColor::all(Color::srgb(0.62, 0.47, 0.28)),
                            MenuAction::QuickStartTwoPlayers,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new("2 Jugadores Rápida (Mismo PC)"),
                            scaled_font(14.0, ts),
                            TextColor(Color::srgb(0.96, 0.90, 0.80)),
                        ));

                        row.spawn((
                            Node {
                                flex_grow: 1.0,
                                padding: UiRect::axes(px(12.0), px(10.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.19, 0.16, 0.13)),
                            BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                            MenuAction::SelectTab(MenuTab::Customize),
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new("Configurar Pueblo, Bot y Reloj..."),
                            scaled_font(13.5, ts),
                            TextColor(Color::srgb(0.92, 0.84, 0.72)),
                        ));
                    });

                    // Accesos rápidos útiles
                    qp.spawn(Node {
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
                            Text::new(format!(
                                "Biblioteca de Estrategias ({})",
                                STRATEGY_CATALOG.len()
                            )),
                            scaled_font(13.0, ts),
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
                            scaled_font(13.0, ts),
                            TextColor(Color::srgb(0.88, 0.82, 0.72)),
                            FullscreenMenuLabel,
                        ));
                    });
                });

                // ---------------------------------------------------------
                // PESTAÑA 2: PERSONALIZAR PARTIDA
                // ---------------------------------------------------------
                card.spawn((
                    Node {
                        display: if ui_state.active_tab == MenuTab::Customize {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8.0),
                        ..default()
                    },
                    TabPanelTag(MenuTab::Customize),
                ))
                .with_children(|cust| {
                    // Estilo de piezas
                    cust.spawn((
                        Text::new("Estilo de piezas"),
                        scaled_font(13.5, ts),
                        TextColor(Color::srgb(0.88, 0.78, 0.62)),
                    ));
                    cust.spawn(Node {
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
                                        padding: UiRect::axes(px(10.0), px(7.0)),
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
                                            width: px(28.0),
                                            height: px(28.0),
                                            ..default()
                                        },
                                    ));
                                    btn.spawn((
                                        Text::new(label),
                                        scaled_font(13.0, ts),
                                        TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                    ));
                                });
                        }
                    });

                    // Modo
                    cust.spawn(Node {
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
                                        padding: UiRect::axes(px(10.0), px(8.0)),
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
                                    scaled_font(13.5, ts),
                                    TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                ));
                        }
                    });

                    // Selector de bot
                    cust.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4.0),
                            padding: UiRect::all(px(10.0)),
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
                                        padding: UiRect::axes(px(10.0), px(5.0)),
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
                                    scaled_font(12.5, ts),
                                    TextColor(Color::srgb(0.96, 0.90, 0.80)),
                                ));

                                hdr.spawn((
                                    Text::new(bot_title_text(config.bot_index, bot)),
                                    scaled_font(15.0, ts),
                                    TextLayout::justify(Justify::Center),
                                    TextColor(Color::srgb(0.96, 0.86, 0.62)),
                                    BotTitleLabel,
                                ));

                                hdr.spawn((
                                    Node {
                                        padding: UiRect::axes(px(10.0), px(5.0)),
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
                                    scaled_font(12.5, ts),
                                    TextColor(Color::srgb(0.96, 0.90, 0.80)),
                                ));
                            });

                        bot_box.spawn((
                            Text::new(bot_meta_text(bot)),
                            scaled_font(12.5, ts),
                            TextColor(Color::srgb(0.76, 0.84, 0.66)),
                            BotMetaLabel,
                        ));
                        bot_box.spawn((
                            Text::new(bot.summary),
                            scaled_font(12.0, ts),
                            TextColor(Color::srgb(0.86, 0.81, 0.74)),
                            BotDescLabel,
                        ));
                    });

                    // Enfrentamiento + intercambiar
                    cust.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(10.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new(matchup_text(config)),
                            scaled_font(13.5, ts),
                            TextColor(Color::srgb(0.94, 0.88, 0.78)),
                            MatchupLabel,
                        ));
                        row.spawn((
                            Node {
                                padding: UiRect::axes(px(10.0), px(5.0)),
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
                            scaled_font(12.5, ts),
                            TextColor(Color::srgb(0.96, 0.90, 0.78)),
                        ));
                    });

                    // Bando + Reloj
                    cust.spawn(Node {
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
                            Text::new(human_side_text(config)),
                            scaled_font(12.0, ts),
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
                            spawn_step_btn(clock_row, MenuAction::PrevTimeControl, "◀", ts);
                            clock_row.spawn((
                                Text::new(format!("Reloj: {}", config.time_control.label())),
                                scaled_font(12.5, ts),
                                TextLayout::justify(Justify::Center),
                                TextColor(Color::srgb(0.95, 0.88, 0.74)),
                                TimeControlLabel,
                            ));
                            spawn_step_btn(clock_row, MenuAction::NextTimeControl, "▶", ts);
                        });
                    });

                    // Perfil de reglas
                    cust.spawn((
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
                                spawn_step_btn(row, MenuAction::PrevRuleProfile, "◀", ts);
                                row.spawn((
                                    Text::new(format!("Reglas: {}", config.rule_profile.label())),
                                    scaled_font(13.0, ts),
                                    TextLayout::justify(Justify::Center),
                                    TextColor(Color::srgb(0.96, 0.88, 0.68)),
                                    RuleProfileLabel,
                                ));
                                spawn_step_btn(row, MenuAction::NextRuleProfile, "▶", ts);
                            });

                        prof_box.spawn((
                            Text::new(config.rule_profile.description()),
                            scaled_font(11.0, ts),
                            TextColor(Color::srgb(0.79, 0.74, 0.65)),
                            RuleProfileDescLabel,
                        ));
                    });

                    cust.spawn((
                        Node {
                            padding: UiRect::axes(px(20.0), px(10.0)),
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
                        Text::new("Comenzar Partida Personalizada"),
                        scaled_font(16.5, ts),
                        TextColor(Color::WHITE),
                    ));
                });

                // ---------------------------------------------------------
                // PESTAÑA 3: PARTIDAS GUARDADAS E IMPORTACIÓN (SQLite local)
                // ---------------------------------------------------------
                card.spawn((
                    Node {
                        display: if ui_state.active_tab == MenuTab::SavedGames {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8.0),
                        padding: UiRect::all(px(10.0)),
                        border: UiRect::all(px(1.2)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                    BorderColor::all(Color::srgb(0.38, 0.29, 0.20)),
                    TabPanelTag(MenuTab::SavedGames),
                ))
                .with_children(|saved| {
                    if let Some(ref notice) = persistence.recovery_notice {
                        saved.spawn((
                            Text::new(format!("Aviso de recuperación: {notice}")),
                            scaled_font(11.5, ts),
                            TextColor(Color::srgb(0.98, 0.72, 0.36)),
                        ));
                    }

                    // Continuar partida activa
                    if let Some(ref active) = persistence.active_game {
                        saved
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::SpaceBetween,
                                    column_gap: px(8.0),
                                    padding: UiRect::axes(px(10.0), px(8.0)),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(8.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.18, 0.29, 0.19)),
                                BorderColor::all(Color::srgb(0.45, 0.76, 0.44)),
                                MenuAction::ResumeActiveGame,
                            ))
                            .observe(on_menu_click)
                            .with_children(|r| {
                                r.spawn((
                                    Text::new(format!("▶ Continuar: {}", active.summary_line())),
                                    scaled_font(12.5, ts),
                                    TextColor(Color::WHITE),
                                ));
                                r.spawn((
                                    Text::new("Reanudar"),
                                    scaled_font(12.5, ts),
                                    TextColor(Color::srgb(0.84, 0.98, 0.80)),
                                ));
                            });
                    } else {
                        saved.spawn((
                            Text::new("No hay partida interrumpida en curso."),
                            scaled_font(12.0, ts),
                            TextColor(Color::srgb(0.72, 0.66, 0.58)),
                        ));
                    }

                    // Importación PGN / FEN y carpetas
                    saved
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(6.0),
                            ..default()
                        })
                        .with_children(|row| {
                            let chips = [
                                (MenuAction::ImportClipboard, "Importar PGN/FEN (Portapapeles)"),
                                (MenuAction::ImportLatestPgn, "Cargar último .pgn"),
                                (MenuAction::OpenPgnFolder, "Carpeta PGN"),
                                (MenuAction::OpenDataFolder, "Carpeta DB"),
                            ];
                            for (act, lbl) in chips {
                                row.spawn((
                                    Node {
                                        flex_grow: 1.0,
                                        padding: UiRect::axes(px(6.0), px(6.0)),
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(px(1.2)),
                                        border_radius: BorderRadius::all(px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.21, 0.17, 0.13)),
                                    BorderColor::all(Color::srgb(0.54, 0.41, 0.25)),
                                    act,
                                ))
                                .observe(on_menu_click)
                                .with_child((
                                    Text::new(lbl),
                                    scaled_font(11.5, ts),
                                    TextColor(Color::srgb(0.94, 0.88, 0.78)),
                                ));
                            }
                        });

                    if let Some(ref msg) = persistence.status_message {
                        saved.spawn((
                            Text::new(msg.clone()),
                            scaled_font(11.5, ts),
                            TextColor(Color::srgb(0.96, 0.78, 0.45)),
                        ));
                    }

                    // Historial reciente con favoritos, filtro y paginación
                    let total_hist = persistence.history_total;
                    let total_pages = total_hist.max(1).div_ceil(5);
                    let cur_page = (persistence.history_page + 1).min(total_pages);
                    saved
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(6.0),
                            ..default()
                        })
                        .with_children(|hrow| {
                            hrow.spawn((
                                Text::new(format!(
                                    "Historial ({total_hist}, pág {cur_page}/{total_pages}):"
                                )),
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.90, 0.82, 0.68)),
                            ));
                            hrow.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: px(5.0),
                                ..default()
                            })
                            .with_children(|controls| {
                                let fav_lbl = if persistence.history_favorites_only {
                                    "Solo ★: Sí"
                                } else {
                                    "Solo ★: No"
                                };
                                for (act, lbl) in [
                                    (MenuAction::ToggleFavoritesFilter, fav_lbl),
                                    (MenuAction::PrevHistoryPage, "< Ant"),
                                    (MenuAction::NextHistoryPage, "Sig >"),
                                ] {
                                    controls
                                        .spawn((
                                            Node {
                                                padding: UiRect::axes(px(7.0), px(3.0)),
                                                border: UiRect::all(px(1.0)),
                                                border_radius: BorderRadius::all(px(4.0)),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                                            BorderColor::all(Color::srgb(0.52, 0.39, 0.24)),
                                            act,
                                        ))
                                        .observe(on_menu_click)
                                        .with_child((
                                            Text::new(lbl),
                                            scaled_font(11.0, ts),
                                            TextColor(Color::srgb(0.94, 0.88, 0.78)),
                                        ));
                                }
                            });
                        });

                    if persistence.history.is_empty() {
                        saved.spawn((
                            Text::new("Sin partidas en esta vista del historial."),
                            scaled_font(11.5, ts),
                            TextColor(Color::srgb(0.68, 0.62, 0.54)),
                        ));
                    } else {
                        for entry in &persistence.history {
                            let star = if entry.favorite { "★" } else { "☆" };
                            saved
                                .spawn(Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: px(6.0),
                                    padding: UiRect::axes(px(8.0), px(5.0)),
                                    border: UiRect::all(px(1.0)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                })
                                .insert(BackgroundColor(Color::srgb(0.16, 0.13, 0.11)))
                                .insert(BorderColor::all(Color::srgb(0.35, 0.27, 0.20)))
                                .with_children(|row| {
                                    row.spawn((
                                        Node {
                                            padding: UiRect::axes(px(7.0), px(3.0)),
                                            border: UiRect::all(px(1.0)),
                                            border_radius: BorderRadius::all(px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.24, 0.19, 0.13)),
                                        BorderColor::all(Color::srgb(0.65, 0.50, 0.26)),
                                        MenuAction::ToggleHistoryFav(entry.id),
                                    ))
                                    .observe(on_menu_click)
                                    .with_child((
                                        Text::new(star),
                                        scaled_font(12.5, ts),
                                        TextColor(Color::srgb(0.98, 0.84, 0.36)),
                                    ));

                                    row.spawn((
                                        Node {
                                            flex_grow: 1.0,
                                            ..default()
                                        },
                                    ))
                                    .with_child((
                                        Text::new(format!(
                                            "{} • [{}] ({} jug.)",
                                            entry.title,
                                            entry.result,
                                            entry.snapshot.moves_uci.len()
                                        )),
                                        scaled_font(11.5, ts),
                                        TextColor(Color::srgb(0.90, 0.85, 0.76)),
                                    ));

                                    for (act, lbl) in [
                                        (MenuAction::LoadHistoryReview(entry.id), "Revisar"),
                                        (MenuAction::LoadHistoryPlay(entry.id), "Desde aquí"),
                                        (MenuAction::DeleteHistory(entry.id), "X"),
                                    ] {
                                        row.spawn((
                                            Node {
                                                padding: UiRect::axes(px(7.0), px(3.0)),
                                                border: UiRect::all(px(1.0)),
                                                border_radius: BorderRadius::all(px(4.0)),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgb(0.23, 0.18, 0.14)),
                                            BorderColor::all(Color::srgb(0.50, 0.38, 0.25)),
                                            act,
                                        ))
                                        .observe(on_menu_click)
                                        .with_child((
                                            Text::new(lbl),
                                            scaled_font(11.0, ts),
                                            TextColor(Color::srgb(0.95, 0.90, 0.82)),
                                        ));
                                    }
                                });
                        }
                    }
                });

                // ---------------------------------------------------------
                // PESTAÑA 4: OPCIONES, ACCESIBILIDAD Y ACTUALIZACIONES
                // ---------------------------------------------------------
                card.spawn((
                    Node {
                        display: if ui_state.active_tab == MenuTab::Options {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10.0),
                        ..default()
                    },
                    TabPanelTag(MenuTab::Options),
                ))
                .with_children(|opts| {
                    // Accesibilidad y audio
                    opts.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8.0),
                            padding: UiRect::all(px(11.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.11, 0.09, 0.08)),
                        BorderColor::all(Color::srgb(0.42, 0.32, 0.21)),
                    ))
                    .with_children(|acc| {
                        acc.spawn((
                            Text::new("Accesibilidad, Texto y Sonido"),
                            scaled_font(14.0, ts),
                            TextColor(Color::srgb(0.95, 0.87, 0.70)),
                        ));
                        acc.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(7.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(px(1.2)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                                BorderColor::all(Color::srgb(0.56, 0.43, 0.27)),
                                MenuAction::CycleTextScale,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new(format!("Texto: {}", prefs.text_scale_label())),
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                                TextScaleLabel,
                            ));

                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(7.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(px(1.2)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                                BorderColor::all(Color::srgb(0.56, 0.43, 0.27)),
                                MenuAction::CycleVolume,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new(format!("Volumen: {}", prefs.volume_label())),
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                                VolumeLabel,
                            ));

                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(7.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(px(1.2)),
                                    border_radius: BorderRadius::all(px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                                BorderColor::all(Color::srgb(0.56, 0.43, 0.27)),
                                MenuAction::ToggleReduceMotion,
                            ))
                            .observe(on_menu_click)
                            .with_child((
                                Text::new(reduce_motion_text(prefs.reduce_motion)),
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.95, 0.90, 0.80)),
                                ReduceMotionLabel,
                            ));
                        });
                    });

                    // Actualizaciones desde GitHub
                    opts.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(7.0),
                            padding: UiRect::all(px(11.0)),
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
                            scaled_font(13.0, ts),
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
                                    padding: UiRect::axes(px(10.0), px(6.0)),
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
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.95, 0.89, 0.78)),
                            ));

                            let check_on = updater.prefs.auto_check_on_startup;
                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(6.0)),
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
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.92, 0.90, 0.82)),
                                AutoCheckLabel,
                            ));

                            let auto_on = updater.prefs.auto_install;
                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    padding: UiRect::axes(px(8.0), px(6.0)),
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
                                scaled_font(12.5, ts),
                                TextColor(Color::srgb(0.92, 0.90, 0.82)),
                                AutoInstallLabel,
                            ));

                            row.spawn((
                                Node {
                                    display: Display::None,
                                    padding: UiRect::axes(px(10.0), px(6.0)),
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
                                scaled_font(12.5, ts),
                                TextColor(Color::WHITE),
                                InstallUpdateLabel,
                            ));
                        });
                    });

                    // Diagnóstico sin datos personales
                    opts.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(8.0),
                        ..default()
                    })
                    .with_children(|drow| {
                        drow.spawn((
                            Text::new(
                                persistence
                                    .status_message
                                    .clone()
                                    .unwrap_or_else(|| "Diagnóstico listo (sin datos personales)".to_string()),
                            ),
                            scaled_font(11.5, ts),
                            TextColor(Color::srgb(0.76, 0.70, 0.60)),
                        ));
                        drow.spawn((
                            Node {
                                padding: UiRect::axes(px(10.0), px(5.0)),
                                border: UiRect::all(px(1.2)),
                                border_radius: BorderRadius::all(px(6.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.22, 0.17, 0.13)),
                            BorderColor::all(Color::srgb(0.56, 0.43, 0.27)),
                            MenuAction::CopyDiagnostics,
                        ))
                        .observe(on_menu_click)
                        .with_child((
                            Text::new("Copiar diagnóstico"),
                            scaled_font(11.5, ts),
                            TextColor(Color::srgb(0.95, 0.89, 0.78)),
                        ));
                    });
                });
            });
        });
}

fn spawn_step_btn(parent: &mut ChildSpawnerCommands, action: MenuAction, label: &str, ts: f32) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(8.0), px(3.0)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(5.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.24, 0.19, 0.14)),
            BorderColor::all(Color::srgb(0.58, 0.43, 0.27)),
            action,
        ))
        .observe(on_menu_click)
        .with_child((
            Text::new(label),
            scaled_font(12.0, ts),
            TextColor(Color::srgb(0.95, 0.90, 0.80)),
        ));
}

fn on_menu_click(
    click: On<PointerClick>,
    actions: Query<&MenuAction>,
    mut ui_state: ResMut<MenuUiState>,
    mut config: ResMut<MatchConfig>,
    mut prefs: ResMut<UserPreferences>,
    mut sound_settings: ResMut<SoundSettings>,
    mut updater: ResMut<UpdaterState>,
    mut persistence: ResMut<PersistenceState>,
    time: Res<Time>,
    mut windows: Query<&mut Window>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        MenuAction::SelectTab(tab) => {
            ui_state.active_tab = tab;
        }
        MenuAction::QuickStartVsBot => {
            config.mode_choice = MenuModeChoice::VsBot;
            commands.insert_resource(GameSession::from_config(&config));
            next_state.set(AppState::Playing);
        }
        MenuAction::QuickStartTwoPlayers => {
            config.mode_choice = MenuModeChoice::TwoPlayers;
            commands.insert_resource(GameSession::from_config(&config));
            next_state.set(AppState::Playing);
        }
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
        MenuAction::CycleTextScale => {
            prefs.cycle_text_scale();
            ui_state.rebuild_requested = true;
        }
        MenuAction::CycleVolume => {
            prefs.cycle_volume(&mut sound_settings);
        }
        MenuAction::ToggleReduceMotion => {
            prefs.toggle_reduce_motion();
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
        MenuAction::ResumeActiveGame => {
            if let Some(snap) = persistence.active_game.clone() {
                match snap.to_session() {
                    Ok(session) => {
                        persistence.status_message = None;
                        commands.insert_resource(session);
                        next_state.set(AppState::Playing);
                    }
                    Err(err) => {
                        persistence.status_message = Some(format!("No se pudo reanudar: {err}"));
                        ui_state.rebuild_requested = true;
                    }
                }
            }
        }
        MenuAction::ImportClipboard => match read_windows_clipboard_text() {
            Ok(raw) => match ChessGame::from_pgn_or_fen(&raw, config.rule_profile) {
                Ok(imported) => {
                    let mut session = GameSession::from_config(&config);
                    session.game = imported;
                    session.board_dirty = true;
                    session.hud_dirty = true;
                    persistence.status_message = None;
                    commands.insert_resource(session);
                    next_state.set(AppState::Playing);
                }
                Err(err) => {
                    persistence.status_message = Some(format!("Importación rechazada: {err}"));
                    ui_state.rebuild_requested = true;
                }
            },
            Err(err) => {
                persistence.status_message = Some(err);
                ui_state.rebuild_requested = true;
            }
        },
        MenuAction::ImportLatestPgn => {
            let pgn_dir = latest_pgn_dir();
            match find_latest_pgn_content(&pgn_dir) {
                Ok((name, raw)) => match ChessGame::from_pgn_or_fen(&raw, config.rule_profile) {
                    Ok(imported) => {
                        let mut session = GameSession::from_config(&config);
                        session.game = imported;
                        session.board_dirty = true;
                        session.hud_dirty = true;
                        persistence.status_message = Some(format!("Cargado {name}"));
                        commands.insert_resource(session);
                        next_state.set(AppState::Playing);
                    }
                    Err(err) => {
                        persistence.status_message =
                            Some(format!("Archivo '{name}' inválido: {err}"));
                        ui_state.rebuild_requested = true;
                    }
                },
                Err(err) => {
                    persistence.status_message = Some(err);
                    ui_state.rebuild_requested = true;
                }
            }
        }
        MenuAction::OpenPgnFolder => {
            let dir = latest_pgn_dir();
            if let Err(err) = open_folder_in_explorer(&dir) {
                persistence.status_message = Some(err);
                ui_state.rebuild_requested = true;
            }
        }
        MenuAction::OpenDataFolder => {
            let dir = app_data_dir();
            if let Err(err) = open_folder_in_explorer(&dir) {
                persistence.status_message = Some(err);
                ui_state.rebuild_requested = true;
            }
        }
        MenuAction::ToggleHistoryFav(id) => {
            if let Err(err) = toggle_favorite_db(&persistence.db_path, id) {
                persistence.status_message = Some(err);
            } else {
                persistence.status_message = None;
                reload_persistence_cache(&mut persistence);
            }
            ui_state.rebuild_requested = true;
        }
        MenuAction::LoadHistoryPlay(id) => {
            if let Some(entry) = persistence.history.iter().find(|e| e.id == id) {
                match entry.snapshot.to_playable_fork_session() {
                    Ok(session) => {
                        persistence.status_message = None;
                        commands.insert_resource(session);
                        next_state.set(AppState::Playing);
                    }
                    Err(err) => {
                        persistence.status_message = Some(format!("Error al cargar: {err}"));
                        ui_state.rebuild_requested = true;
                    }
                }
            }
        }
        MenuAction::LoadHistoryReview(id) => {
            if let Some(entry) = persistence.history.iter().find(|e| e.id == id) {
                match entry.snapshot.to_session() {
                    Ok(session) => {
                        persistence.status_message = None;
                        commands.insert_resource(ReviewSession::from_game_session(&session));
                        next_state.set(AppState::Review);
                    }
                    Err(err) => {
                        persistence.status_message = Some(format!("Error al revisar: {err}"));
                        ui_state.rebuild_requested = true;
                    }
                }
            }
        }
        MenuAction::DeleteHistory(id) => {
            if let Err(err) = delete_history_entry_db(&persistence.db_path, id) {
                persistence.status_message = Some(err);
            } else {
                persistence.status_message = None;
                reload_persistence_cache(&mut persistence);
            }
            ui_state.rebuild_requested = true;
        }
        MenuAction::ToggleFavoritesFilter => {
            persistence.history_favorites_only = !persistence.history_favorites_only;
            persistence.history_page = 0;
            reload_persistence_cache(&mut persistence);
            ui_state.rebuild_requested = true;
        }
        MenuAction::PrevHistoryPage => {
            if persistence.history_page > 0 {
                persistence.history_page -= 1;
                reload_persistence_cache(&mut persistence);
                ui_state.rebuild_requested = true;
            }
        }
        MenuAction::NextHistoryPage => {
            let total_pages = persistence.history_total.max(1).div_ceil(5);
            if persistence.history_page + 1 < total_pages {
                persistence.history_page += 1;
                reload_persistence_cache(&mut persistence);
                ui_state.rebuild_requested = true;
            }
        }
        MenuAction::CopyDiagnostics => {
            let fps = if time.delta_secs() > 0.0001 {
                1.0 / time.delta_secs()
            } else {
                0.0
            };
            let txt = format_diagnostics_report(CURRENT_VERSION, &persistence, fps);
            persistence.status_message = Some(if copy_text_to_windows_clipboard(&txt) {
                "Diagnóstico copiado al portapapeles.".to_string()
            } else {
                "No se pudo copiar el diagnóstico.".to_string()
            });
            ui_state.rebuild_requested = true;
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
            Without<QuickSummaryLabel>,
        ),
    >,
    mut prof_q: Query<
        &mut Text,
        (
            With<RuleProfileLabel>,
            Without<TimeControlLabel>,
            Without<RuleProfileDescLabel>,
            Without<QuickSummaryLabel>,
        ),
    >,
    mut desc_q: Query<
        &mut Text,
        (
            With<RuleProfileDescLabel>,
            Without<TimeControlLabel>,
            Without<RuleProfileLabel>,
            Without<QuickSummaryLabel>,
        ),
    >,
    mut quick_q: Query<
        &mut Text,
        (
            With<QuickSummaryLabel>,
            Without<TimeControlLabel>,
            Without<RuleProfileLabel>,
            Without<RuleProfileDescLabel>,
        ),
    >,
) {
    if !config.is_changed() {
        return;
    }
    if let Ok(mut txt) = clock_q.single_mut() {
        set_text_if_changed(&mut txt, &format!("Reloj: {}", config.time_control.label()));
    }
    if let Ok(mut txt) = prof_q.single_mut() {
        set_text_if_changed(
            &mut txt,
            &format!("Reglas: {}", config.rule_profile.label()),
        );
    }
    if let Ok(mut txt) = desc_q.single_mut() {
        set_text_if_changed(&mut txt, config.rule_profile.description());
    }
    if let Ok(mut txt) = quick_q.single_mut() {
        set_text_if_changed(&mut txt, &quick_summary_text(&config));
    }
}

fn sync_menu_prefs_ui(
    prefs: Res<UserPreferences>,
    mut scale_q: Query<
        &mut Text,
        (
            With<TextScaleLabel>,
            Without<VolumeLabel>,
            Without<ReduceMotionLabel>,
        ),
    >,
    mut vol_q: Query<
        &mut Text,
        (
            With<VolumeLabel>,
            Without<TextScaleLabel>,
            Without<ReduceMotionLabel>,
        ),
    >,
    mut motion_q: Query<
        &mut Text,
        (
            With<ReduceMotionLabel>,
            Without<TextScaleLabel>,
            Without<VolumeLabel>,
        ),
    >,
) {
    if !prefs.is_changed() {
        return;
    }
    if let Ok(mut txt) = scale_q.single_mut() {
        set_text_if_changed(&mut txt, &format!("Texto: {}", prefs.text_scale_label()));
    }
    if let Ok(mut txt) = vol_q.single_mut() {
        set_text_if_changed(&mut txt, &format!("Volumen: {}", prefs.volume_label()));
    }
    if let Ok(mut txt) = motion_q.single_mut() {
        set_text_if_changed(&mut txt, reduce_motion_text(prefs.reduce_motion));
    }
}

fn reduce_motion_text(on: bool) -> &'static str {
    if on {
        "Animaciones: Reducidas"
    } else {
        "Animaciones: Completas"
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
        set_text_if_changed(&mut txt, &updater.status_line());
    }
    if let Ok(mut txt) = texts.p1().single_mut() {
        set_text_if_changed(
            &mut txt,
            auto_check_text(updater.prefs.auto_check_on_startup),
        );
    }
    if let Ok(mut txt) = texts.p2().single_mut() {
        set_text_if_changed(&mut txt, auto_install_text(updater.prefs.auto_install));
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
        set_text_if_changed(&mut txt, &format!("Actualizar a {tag}"));
    }
}

fn refresh_menu_tabs(
    ui_state: Res<MenuUiState>,
    mut tab_btns: Query<
        (&TabButtonTag, &mut BackgroundColor, &mut BorderColor),
        (Without<ModeButtonTag>, Without<StyleButtonTag>),
    >,
    mut tab_panels: Query<
        (&TabPanelTag, &mut Node),
        (
            Without<BotSelectorPanel>,
            Without<SwapFactionsBtn>,
            Without<HumanSideButton>,
        ),
    >,
) {
    if !ui_state.is_changed() {
        return;
    }
    for (tag, mut bg, mut border) in &mut tab_btns {
        if tag.0 == ui_state.active_tab {
            *bg = BackgroundColor(Color::srgb(0.42, 0.27, 0.14));
            *border = BorderColor::all(Color::srgb(0.92, 0.72, 0.36));
        } else {
            *bg = BackgroundColor(Color::srgb(0.19, 0.15, 0.12));
            *border = BorderColor::all(Color::srgb(0.36, 0.28, 0.20));
        }
    }
    for (tag, mut node) in &mut tab_panels {
        let next = if tag.0 == ui_state.active_tab {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != next {
            node.display = next;
        }
    }
}

fn refresh_menu_config(
    config: Res<MatchConfig>,
    sprites: Res<PieceSprites>,
    windows: Query<&Window>,
    mut mode_btns: Query<
        (&ModeButtonTag, &mut BackgroundColor, &mut BorderColor),
        (Without<StyleButtonTag>, Without<TabButtonTag>),
    >,
    mut style_btns: Query<
        (&StyleButtonTag, &mut BackgroundColor, &mut BorderColor),
        (Without<ModeButtonTag>, Without<TabButtonTag>),
    >,
    mut bot_panel_q: Query<
        &mut Node,
        (
            With<BotSelectorPanel>,
            Without<SwapFactionsBtn>,
            Without<HumanSideButton>,
            Without<TabPanelTag>,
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
            Without<TabPanelTag>,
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
            Without<TabPanelTag>,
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
        let next = match win.mode {
            WindowMode::Windowed => "Pantalla Completa (F11)",
            _ => "Modo Ventana (F11)",
        };
        set_text_if_changed(&mut txt, next);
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
        set_text_if_changed(&mut txt, &bot_title_text(config.bot_index, bot));
    }
    if let Ok(mut txt) = bot_meta_q.single_mut() {
        set_text_if_changed(&mut txt, &bot_meta_text(bot));
    }
    if let Ok(mut txt) = bot_desc_q.single_mut() {
        set_text_if_changed(&mut txt, bot.summary);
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
        set_text_if_changed(&mut txt, &matchup_text(&config));
    }

    if let Ok(mut node) = human_btn_q.single_mut() {
        node.display = if is_vs_bot {
            Display::Flex
        } else {
            Display::None
        };
    }

    if let Ok(mut txt) = human_lbl_q.single_mut() {
        set_text_if_changed(&mut txt, &human_side_text(&config));
    }
}

fn latest_pgn_dir() -> std::path::PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return std::path::PathBuf::from(profile)
            .join("Documents")
            .join("AjedrezOriginario")
            .join("partidas");
    }
    app_data_dir().join("partidas")
}

fn find_latest_pgn_content(dir: &std::path::Path) -> Result<(String, String), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|_| "Aún no existe carpeta con archivos .pgn exportados.".to_string())?;
    let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pgn"))
        {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(bt, _)| mtime > *bt) {
                best = Some((mtime, p));
            }
        }
    }
    let (_, path) = best.ok_or_else(|| "No hay archivos .pgn en la carpeta.".to_string())?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("partida.pgn")
        .to_string();
    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("No se pudo leer '{name}': {e}"))?;
    Ok((name, content))
}

fn quick_summary_text(cfg: &MatchConfig) -> String {
    let bot = &BOT_PROFILES[cfg.bot_index % BOT_PROFILES.len()];
    format!(
        "Configuración lista: {} vs {}  •  Bot: {} ({})  •  Reloj: {}  •  Reglas: {}",
        cfg.white_faction.display_name(),
        cfg.black_faction.display_name(),
        bot.name,
        bot.rating.label(),
        cfg.time_control.label(),
        cfg.rule_profile.label()
    )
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
    format!("Tu bando: {} — {}", faction.display_name(), side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_tabs_switch_visibility_exclusively() {
        let mut app = App::new();
        app.init_resource::<MenuUiState>();
        app.add_systems(Update, refresh_menu_tabs);

        let tabs = [
            MenuTab::QuickPlay,
            MenuTab::Customize,
            MenuTab::SavedGames,
            MenuTab::Options,
        ];
        let mut panel_entities = Vec::new();
        for tab in tabs {
            let e = app
                .world_mut()
                .spawn((
                    TabPanelTag(tab),
                    Node {
                        display: if tab == MenuTab::QuickPlay {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        ..default()
                    },
                ))
                .id();
            panel_entities.push((tab, e));
        }

        for target in tabs {
            app.world_mut().resource_mut::<MenuUiState>().active_tab = target;
            app.update();
            for &(tab, ent) in &panel_entities {
                let node = app.world().get::<Node>(ent).unwrap();
                let expected = if tab == target {
                    Display::Flex
                } else {
                    Display::None
                };
                assert_eq!(
                    node.display, expected,
                    "panel {tab:?} con pestaña activa {target:?}"
                );
            }
        }
    }
}
