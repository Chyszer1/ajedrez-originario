use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures_lite::future};
use chess_core::{GameMode, Move, choose_best_move_for_bot, evaluate_position_cp};

use crate::sound::{ChessSoundEvent, sound_for_move};
use crate::state::{AppState, GameSession};

#[derive(Component)]
pub struct AiMoveTask(Task<Option<Move>>);

#[derive(Component)]
struct LiveEvalTask {
    ply: usize,
    task: Task<i32>,
}

pub struct AiRunnerPlugin;

impl Plugin for AiRunnerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                spawn_ai_task,
                poll_ai_task,
                spawn_live_eval_task,
                poll_live_eval_task,
            )
                .run_if(in_state(AppState::Playing)),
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
    mut sound_writer: MessageWriter<ChessSoundEvent>,
) {
    for (entity, mut task) in &mut tasks {
        if let Some(result) = future::block_on(future::poll_once(&mut task.0)) {
            commands.entity(entity).despawn();
            session.ai_thinking = false;

            if session.is_ai_turn() {
                if let Some(mv) = result {
                    if session.game.apply_legal_move(mv).is_ok() {
                        let status = session.game.status();
                        if let Some(last) = session.game.last_move().cloned() {
                            session.apply_clock_increment(last.mover_color);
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
                }
            }
            session.board_dirty = true;
            session.hud_dirty = true;
        }
    }
}

fn spawn_live_eval_task(
    mut commands: Commands,
    session: Res<GameSession>,
    existing: Query<(), With<LiveEvalTask>>,
) {
    let ply = session.game.history().len();
    if ply == session.eval_ply || !existing.is_empty() {
        return;
    }
    let pos = session.game.position().clone();
    let task = AsyncComputeTaskPool::get().spawn(async move { evaluate_position_cp(&pos, 2) });
    commands.spawn((LiveEvalTask { ply, task }, DespawnOnExit(AppState::Playing)));
}

fn poll_live_eval_task(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut tasks: Query<(Entity, &mut LiveEvalTask)>,
) {
    for (entity, mut eval_task) in &mut tasks {
        if let Some(cp) = future::block_on(future::poll_once(&mut eval_task.task)) {
            commands.entity(entity).despawn();
            if session.game.history().len() == eval_task.ply {
                session.live_eval_cp = cp;
                session.eval_ply = eval_task.ply;
            }
        }
    }
}
