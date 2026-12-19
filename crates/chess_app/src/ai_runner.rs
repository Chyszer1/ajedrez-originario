use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures_lite::future};
use chess_core::{GameMode, Move, choose_best_move_for_bot};

use crate::state::{AppState, GameSession};

#[derive(Component)]
pub struct AiMoveTask(Task<Option<Move>>);

pub struct AiRunnerPlugin;

impl Plugin for AiRunnerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_ai_task, poll_ai_task).run_if(in_state(AppState::Playing)),
        );
    }
}

fn spawn_ai_task(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    existing: Query<(), With<AiMoveTask>>,
) {
    if !existing.is_empty() || session.ai_thinking || !session.is_ai_turn() {
        return;
    }

    let GameMode::VsAi { bot_id, .. } = session.mode else {
        return;
    };

    let pos = session.game.position().clone();
    let history_uci = session.game.uci_history();
    session.ai_thinking = true;
    session.hud_dirty = true;

    let pool = AsyncComputeTaskPool::get();
    let task = pool.spawn(async move { choose_best_move_for_bot(&pos, &history_uci, bot_id) });
    commands.spawn((AiMoveTask(task), DespawnOnExit(AppState::Playing)));
}

fn poll_ai_task(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut tasks: Query<(Entity, &mut AiMoveTask)>,
) {
    for (entity, mut task) in &mut tasks {
        if let Some(result) = future::block_on(future::poll_once(&mut task.0)) {
            commands.entity(entity).despawn();
            session.ai_thinking = false;

            if session.is_ai_turn() {
                if let Some(mv) = result {
                    let _ = session.game.apply_legal_move(mv);
                    session.selected = None;
                    session.legal_targets.clear();
                }
            }
            session.board_dirty = true;
            session.hud_dirty = true;
        }
    }
}
