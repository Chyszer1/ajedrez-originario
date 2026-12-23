#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode, WindowResolution};
use bevy::winit::{UpdateMode, WINIT_WINDOWS, WinitSettings};
use std::path::PathBuf;
use std::time::Duration;

mod ai_runner;
mod assets;
mod board_2d;
mod hud;
mod local_ai;
mod menu;
mod persistence;
mod prefs;
mod review;
mod sound;
mod state;
mod strategies_ui;
mod theme;
mod updater;

use ai_runner::AiRunnerPlugin;
use assets::PieceSprites;
use bevy::tasks::AsyncComputeTaskPool;
use board_2d::Board2dPlugin;
use hud::HudPlugin;
use local_ai::{LocalAiRegistry, detect_local_ai_snapshot};
use menu::MenuPlugin;
use persistence::PersistencePlugin;
use prefs::PrefsPlugin;
use review::{PendingStartupAiProbe, ReviewPlugin};
use sound::SoundPlugin;
use state::{AppState, BoardMetrics, MatchConfig};
use strategies_ui::StrategiesUiPlugin;
use updater::UpdaterPlugin;

fn resolve_assets_dir() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("assets"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets"));
        candidates.push(cwd.join("crates/chess_app/assets"));
    }
    candidates.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets"
    )));

    for c in candidates {
        if c.join("sprites/mapuche/king.png").exists() {
            return c.to_string_lossy().into_owned();
        }
    }
    concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string()
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn set_window_icon(windows: Query<Entity, With<PrimaryWindow>>, sprites: Res<PieceSprites>) {
    let Ok(entity) = windows.single() else {
        return;
    };
    let (rgba, width, height) = sprites.app_icon_rgba();
    if let Ok(icon) = winit::window::Icon::from_rgba(rgba.to_vec(), width, height) {
        WINIT_WINDOWS.with_borrow(|ww| {
            if let Some(winit_window) = ww.get_window(entity) {
                winit_window.set_window_icon(Some(icon));
            }
        });
    }
}

fn toggle_fullscreen_hotkey(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F11) {
        return;
    }
    if let Ok(mut win) = windows.single_mut() {
        win.mode = match win.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.09, 0.075, 0.068)))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_millis(120)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(450)),
        })
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Ajedrez Originario — Mapuche vs Rapa Nui".to_string(),
                        resolution: WindowResolution::new(1280, 820),
                        resizable: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: resolve_assets_dir(),
                    ..default()
                }),
        )
        .init_state::<AppState>()
        .init_resource::<MatchConfig>()
        .init_resource::<BoardMetrics>()
        .init_resource::<PieceSprites>()
        .init_resource::<LocalAiRegistry>()
        .add_systems(
            Startup,
            (spawn_camera, set_window_icon, start_local_ai_probe),
        )
        .add_systems(Update, toggle_fullscreen_hotkey)
        .add_plugins((
            MenuPlugin,
            StrategiesUiPlugin,
            Board2dPlugin,
            HudPlugin,
            ReviewPlugin,
            UpdaterPlugin,
            PersistencePlugin,
            PrefsPlugin,
            SoundPlugin,
            AiRunnerPlugin,
        ))
        .run();
}

fn start_local_ai_probe(mut commands: Commands, mut registry: ResMut<LocalAiRegistry>) {
    registry.scanning = true;
    let task = AsyncComputeTaskPool::get().spawn(async move { detect_local_ai_snapshot() });
    commands.insert_resource(PendingStartupAiProbe(Some(task)));
}
