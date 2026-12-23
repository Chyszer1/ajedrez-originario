use bevy::prelude::*;
use chess_core::{
    BOT_PROFILES, ChessStrategy, ComplexityLevel, GamePhase, HistoricalSchool, STRATEGY_CATALOG,
    StrategicStyle,
};

use crate::assets::PieceSprites;
use crate::state::{AppState, StrategyBrowserState, StrategyCategory, TaxonomyTab};
use crate::theme::ui_font;

const PAGE_SIZE: usize = 6;

#[derive(Component, Clone, Copy)]
enum BrowserAction {
    BackToMenu,
    SelectTab(TaxonomyTab),
    SelectCategory(StrategyCategory),
    PrevPage,
    NextPage,
}

#[derive(Component)]
struct BrowserRoot;

pub struct StrategiesUiPlugin;

impl Plugin for StrategiesUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StrategyBrowserState>()
            .add_systems(OnEnter(AppState::Strategies), spawn_strategies_screen)
            .add_systems(
                Update,
                rebuild_on_change.run_if(in_state(AppState::Strategies)),
            );
    }
}

fn spawn_strategies_screen(
    mut commands: Commands,
    browser: Res<StrategyBrowserState>,
    sprites: Res<PieceSprites>,
) {
    build_browser_tree(&mut commands, &browser, &sprites);
}

fn rebuild_on_change(
    mut commands: Commands,
    browser: Res<StrategyBrowserState>,
    sprites: Res<PieceSprites>,
    root_q: Query<Entity, With<BrowserRoot>>,
) {
    if !browser.is_changed() {
        return;
    }
    for ent in &root_q {
        commands.entity(ent).despawn();
    }
    build_browser_tree(&mut commands, &browser, &sprites);
}

fn filtered_strategies(cat: StrategyCategory) -> Vec<&'static ChessStrategy> {
    STRATEGY_CATALOG
        .iter()
        .filter(|s| match cat {
            StrategyCategory::All => true,
            StrategyCategory::School(sc) => s.school == sc,
            StrategyCategory::Style(st) => s.style == st,
            StrategyCategory::Phase(ph) => s.phase == ph,
            StrategyCategory::Complexity(lv) => s.complexity == lv,
        })
        .collect()
}

fn sub_categories(tab: TaxonomyTab) -> Vec<(&'static str, StrategyCategory)> {
    match tab {
        TaxonomyTab::All => vec![("Todas", StrategyCategory::All)],
        TaxonomyTab::BySchool => vec![
            (
                "Romántica",
                StrategyCategory::School(HistoricalSchool::Romantic),
            ),
            (
                "Clásica",
                StrategyCategory::School(HistoricalSchool::Classical),
            ),
            (
                "Hipermoderna",
                StrategyCategory::School(HistoricalSchool::Hypermodern),
            ),
            (
                "Soviética",
                StrategyCategory::School(HistoricalSchool::Soviet),
            ),
            (
                "Moderna",
                StrategyCategory::School(HistoricalSchool::Modern),
            ),
            (
                "Era IA",
                StrategyCategory::School(HistoricalSchool::NeuralAi),
            ),
        ],
        TaxonomyTab::ByStyle => vec![
            (
                "Ataque",
                StrategyCategory::Style(StrategicStyle::AggressiveAttack),
            ),
            (
                "Posicional",
                StrategyCategory::Style(StrategicStyle::PositionalControl),
            ),
            (
                "Hipermoderno",
                StrategyCategory::Style(StrategicStyle::HypermodernCounter),
            ),
            (
                "Profilaxis",
                StrategyCategory::Style(StrategicStyle::ProphylacticSolid),
            ),
            (
                "Finales",
                StrategyCategory::Style(StrategicStyle::EndgameTechnique),
            ),
            (
                "Espacio IA",
                StrategyCategory::Style(StrategicStyle::DynamicSpaceAi),
            ),
        ],
        TaxonomyTab::ByPhase => vec![
            ("Apertura", StrategyCategory::Phase(GamePhase::Opening)),
            (
                "Medio Juego",
                StrategyCategory::Phase(GamePhase::Middlegame),
            ),
            ("Final", StrategyCategory::Phase(GamePhase::Endgame)),
            ("Transversal", StrategyCategory::Phase(GamePhase::Universal)),
        ],
        TaxonomyTab::ByComplexity => vec![
            (
                "Iniciación",
                StrategyCategory::Complexity(ComplexityLevel::Beginner),
            ),
            (
                "Intermedio",
                StrategyCategory::Complexity(ComplexityLevel::Intermediate),
            ),
            (
                "Avanzado",
                StrategyCategory::Complexity(ComplexityLevel::Advanced),
            ),
            (
                "Maestro",
                StrategyCategory::Complexity(ComplexityLevel::Master),
            ),
        ],
    }
}

fn bots_using_strategy(strategy_id: &str) -> String {
    let names: Vec<&str> = BOT_PROFILES
        .iter()
        .filter(|b| b.strategy_ids.contains(&strategy_id))
        .map(|b| b.name)
        .collect();
    if names.is_empty() {
        "Referencia teórica".to_string()
    } else {
        format!("Bots: {}", names.join(", "))
    }
}

fn build_browser_tree(
    commands: &mut Commands,
    browser: &StrategyBrowserState,
    sprites: &PieceSprites,
) {
    let list = filtered_strategies(browser.category);
    let total_pages = list.len().max(1).div_ceil(PAGE_SIZE);
    let page = browser.page.min(total_pages.saturating_sub(1));
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(list.len());
    let visible = &list[start..end];

    commands
        .spawn((
            Node {
                width: percent(100.0),
                height: percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(12.0),
                padding: UiRect::all(px(22.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.09, 0.075, 0.068)),
            BrowserRoot,
            DespawnOnExit(AppState::Strategies),
        ))
        .with_children(|root| {
            // Cabecera
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(12.0),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn((
                        ImageNode::new(sprites.app_logo()),
                        Node {
                            width: px(42.0),
                            height: px(42.0),
                            ..default()
                        },
                    ));
                    left.spawn((
                        Text::new(format!(
                            "Biblioteca de Estrategias ({} estrategias descargadas y categorizadas)",
                            STRATEGY_CATALOG.len()
                        )),
                        ui_font(22.0),
                        TextColor(Color::srgb(0.95, 0.85, 0.65)),
                    ));
                });

                hdr.spawn((
                    Node {
                        padding: UiRect::axes(px(16.0), px(9.0)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.24, 0.18, 0.14)),
                    BorderColor::all(Color::srgb(0.65, 0.48, 0.28)),
                    BrowserAction::BackToMenu,
                ))
                .observe(on_browser_click)
                .with_child((
                    Text::new("← Volver al Menú"),
                    ui_font(14.5),
                    TextColor(Color::srgb(0.96, 0.90, 0.80)),
                ));
            });

            // Pestañas de taxonomía
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(8.0),
                ..default()
            })
            .with_children(|tabs| {
                let items = [
                    (TaxonomyTab::All, "Todas"),
                    (TaxonomyTab::BySchool, "Por Era / Escuela"),
                    (TaxonomyTab::ByStyle, "Por Estilo"),
                    (TaxonomyTab::ByPhase, "Por Fase"),
                    (TaxonomyTab::ByComplexity, "Por Complejidad"),
                ];
                for (tab, label) in items {
                    let active = tab == browser.tab;
                    tabs.spawn((
                        Node {
                            padding: UiRect::axes(px(14.0), px(8.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(if active {
                            Color::srgb(0.38, 0.25, 0.14)
                        } else {
                            Color::srgb(0.18, 0.14, 0.12)
                        }),
                        BorderColor::all(if active {
                            Color::srgb(0.92, 0.72, 0.36)
                        } else {
                            Color::srgb(0.35, 0.27, 0.20)
                        }),
                        BrowserAction::SelectTab(tab),
                    ))
                    .observe(on_browser_click)
                    .with_child((
                        Text::new(label),
                        ui_font(14.0),
                        TextColor(Color::srgb(0.95, 0.90, 0.82)),
                    ));
                }
            });

            // Subcategorías
            if browser.tab != TaxonomyTab::All {
                root.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(8.0),
                    row_gap: px(6.0),
                    ..default()
                })
                .with_children(|subs| {
                    for (label, cat) in sub_categories(browser.tab) {
                        let active = cat == browser.category;
                        subs.spawn((
                            Node {
                                padding: UiRect::axes(px(12.0), px(6.0)),
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8.0)),
                                ..default()
                            },
                            BackgroundColor(if active {
                                Color::srgb(0.30, 0.22, 0.14)
                            } else {
                                Color::srgb(0.14, 0.11, 0.10)
                            }),
                            BorderColor::all(if active {
                                Color::srgb(0.85, 0.68, 0.35)
                            } else {
                                Color::srgb(0.30, 0.23, 0.17)
                            }),
                            BrowserAction::SelectCategory(cat),
                        ))
                        .observe(on_browser_click)
                        .with_child((
                            Text::new(label),
                            ui_font(13.0),
                            TextColor(Color::srgb(0.92, 0.86, 0.76)),
                        ));
                    }
                });
            }

            // Tarjetas de estrategias (2 columnas x 3 filas)
            root.spawn(Node {
                flex_grow: 1.0,
                display: Display::Grid,
                grid_template_columns: vec![GridTrack::flex(1.0), GridTrack::flex(1.0)],
                column_gap: px(12.0),
                row_gap: px(12.0),
                ..default()
            })
            .with_children(|grid| {
                for strat in visible {
                    grid.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(5.0),
                            padding: UiRect::all(px(14.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(10.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.14, 0.11, 0.095)),
                        BorderColor::all(Color::srgb(0.42, 0.31, 0.21)),
                    ))
                    .with_children(|card| {
                        card.spawn((
                            Text::new(format!("{}   •   {}", strat.name, strat.key_moves)),
                            ui_font(15.5),
                            TextColor(Color::srgb(0.96, 0.86, 0.66)),
                        ));
                        card.spawn((
                            Text::new(format!(
                                "{} | {} | {} | Nivel: {}",
                                strat.school.display_name(),
                                strat.style.display_name(),
                                strat.phase.display_name(),
                                strat.complexity.display_name()
                            )),
                            ui_font(12.0),
                            TextColor(Color::srgb(0.75, 0.68, 0.56)),
                        ));
                        card.spawn((
                            Text::new(strat.summary),
                            ui_font(13.0),
                            TextColor(Color::srgb(0.90, 0.86, 0.80)),
                        ));
                        card.spawn((
                            Text::new(bots_using_strategy(strat.id)),
                            ui_font(12.0),
                            TextColor(Color::srgb(0.76, 0.84, 0.66)),
                        ));
                    });
                }
            });

            // Paginación
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(16.0),
                ..default()
            })
            .with_children(|pager| {
                pager
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(14.0), px(8.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                        BrowserAction::PrevPage,
                    ))
                    .observe(on_browser_click)
                    .with_child((
                        Text::new("◀ Anterior"),
                        ui_font(13.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                    ));

                pager.spawn((
                    Text::new(format!(
                        "Página {} de {}  ({} resultados)",
                        page + 1,
                        total_pages,
                        list.len()
                    )),
                    ui_font(14.0),
                    TextColor(Color::srgb(0.88, 0.80, 0.66)),
                ));

                pager
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(14.0), px(8.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.20, 0.16, 0.13)),
                        BorderColor::all(Color::srgb(0.50, 0.38, 0.24)),
                        BrowserAction::NextPage,
                    ))
                    .observe(on_browser_click)
                    .with_child((
                        Text::new("Siguiente ▶"),
                        ui_font(13.5),
                        TextColor(Color::srgb(0.94, 0.88, 0.78)),
                    ));
            });
        });
}

fn on_browser_click(
    click: On<PointerClick>,
    actions: Query<&BrowserAction>,
    mut browser: ResMut<StrategyBrowserState>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(click.entity) else {
        return;
    };
    match *action {
        BrowserAction::BackToMenu => {
            next_state.set(AppState::Menu);
        }
        BrowserAction::SelectTab(tab) => {
            browser.tab = tab;
            browser.category = sub_categories(tab)[0].1;
            browser.page = 0;
        }
        BrowserAction::SelectCategory(cat) => {
            browser.category = cat;
            browser.page = 0;
        }
        BrowserAction::PrevPage => {
            browser.page = browser.page.saturating_sub(1);
        }
        BrowserAction::NextPage => {
            let total = filtered_strategies(browser.category).len();
            let total_pages = total.max(1).div_ceil(PAGE_SIZE);
            if browser.page + 1 < total_pages {
                browser.page += 1;
            }
        }
    }
}
