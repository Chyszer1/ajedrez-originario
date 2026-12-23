use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures_lite::future};
use chess_core::{GameMode, Move, choose_best_move_for_bot, evaluate_position_cp};

use crate::sound::{ChessSoundEvent, sound_for_move};
use crate::state::{AppState, GameSession};

#[derive(Component)]
pub struct AiMoveTask {
    revision: u64,
    task: Task<Option<Move>>,
}

#[derive(Component)]
struct LiveEvalTask {
    revision: u64,
    ply: usize,
    task: Task<i32>,
}

pub struct AiRunnerPlugin;

impl Plugin for AiRunnerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                cleanup_stale_async_tasks,
                spawn_ai_task,
                poll_ai_task,
                spawn_live_eval_task,
                poll_live_eval_task,
            )
                .chain()
                .run_if(in_state(AppState::Playing)),
        );
    }
}

fn cleanup_stale_async_tasks(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    ai_tasks: Query<(Entity, &AiMoveTask)>,
    eval_tasks: Query<(Entity, &LiveEvalTask)>,
) {
    let mut cleared_ai = false;
    for (ent, task) in &ai_tasks {
        if task.revision != session.game_revision || session.game.status().is_over() {
            commands.entity(ent).despawn();
            cleared_ai = true;
        }
    }
    if cleared_ai && session.ai_thinking {
        session.ai_thinking = false;
        session.hud_dirty = true;
    }

    for (ent, task) in &eval_tasks {
        if task.revision != session.game_revision || session.game.status().is_over() {
            commands.entity(ent).despawn();
        }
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
    let revision = session.game_revision;
    session.ai_thinking = true;
    session.hud_dirty = true;

    let pool = AsyncComputeTaskPool::get();
    let task = pool.spawn(async move { choose_best_move_for_bot(&pos, &history_uci, bot_id) });
    commands.spawn((
        AiMoveTask { revision, task },
        DespawnOnExit(AppState::Playing),
    ));
}

fn poll_ai_task(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut tasks: Query<(Entity, &mut AiMoveTask)>,
    mut sound_writer: MessageWriter<ChessSoundEvent>,
) {
    for (entity, mut ai_task) in &mut tasks {
        if let Some(result) = future::block_on(future::poll_once(&mut ai_task.task)) {
            commands.entity(entity).despawn();
            if ai_task.revision != session.game_revision {
                // Descartar respuesta obsoleta tras Reiniciar / Deshacer / Rendirse
                continue;
            }
            session.ai_thinking = false;

            if session.is_ai_turn()
                && let Some(mv) = result
            {
                if session.game.apply_legal_move(mv).is_ok() {
                    let status = session.game.status();
                    if let Some(last) = session.game.last_move().cloned() {
                        session.record_move_played(last.mover_color);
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
    if !session.game.rule_profile().shows_live_eval() {
        return;
    }
    let ply = session.game.history().len();
    if ply == session.eval_ply || !existing.is_empty() {
        return;
    }
    let pos = session.game.position().clone();
    let revision = session.game_revision;
    let task = AsyncComputeTaskPool::get().spawn(async move { evaluate_position_cp(&pos, 2) });
    commands.spawn((
        LiveEvalTask {
            revision,
            ply,
            task,
        },
        DespawnOnExit(AppState::Playing),
    ));
}

fn poll_live_eval_task(
    mut commands: Commands,
    mut session: ResMut<GameSession>,
    mut tasks: Query<(Entity, &mut LiveEvalTask)>,
) {
    for (entity, mut eval_task) in &mut tasks {
        if let Some(cp) = future::block_on(future::poll_once(&mut eval_task.task)) {
            commands.entity(entity).despawn();
            if can_accept_eval_result(
                eval_task.revision,
                eval_task.ply,
                session.game_revision,
                session.game.history().len(),
            ) {
                session.live_eval_cp = cp;
                session.eval_ply = eval_task.ply;
            }
        }
    }
}

fn can_accept_eval_result(
    task_rev: u64,
    task_ply: usize,
    session_rev: u64,
    session_ply: usize,
) -> bool {
    task_rev == session_rev && task_ply == session_ply
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::MatchConfig;
    use chess_core::{Color, Square};

    #[test]
    fn stale_async_eval_after_e4_undo_d4_is_discarded() {
        let cfg = MatchConfig::default();
        let mut session = GameSession::from_config(&cfg);

        // 1. Jugar e4 (ply 1)
        session
            .game
            .try_make_move(Square::E2, Square::E4, None)
            .unwrap();
        session.record_move_played(Color::White);
        let e4_rev = session.game_revision;
        let e4_ply = session.game.history().len();
        assert_eq!(e4_ply, 1);

        // 2. Deshacer y jugar d4 (también ply 1, distinta revisión)
        assert!(session.undo_last_human_turn());
        session
            .game
            .try_make_move(Square::D2, Square::D4, None)
            .unwrap();
        session.record_move_played(Color::White);
        assert_eq!(session.game.history().len(), 1);

        // La evaluación tardía de e4 tiene ply == 1 igual que d4, pero su revisión quedó obsoleta
        assert!(!can_accept_eval_result(
            e4_rev,
            e4_ply,
            session.game_revision,
            session.game.history().len(),
        ));

        // 3. Reiniciar invalida cualquier bot o evaluación previa
        let prev_rev = session.game_revision;
        session.reset();
        assert_ne!(prev_rev, session.game_revision);
        assert!(!can_accept_eval_result(
            prev_rev,
            1,
            session.game_revision,
            session.game.history().len(),
        ));
    }
}
