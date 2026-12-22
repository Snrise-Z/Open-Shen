use open_shen_ecs::prelude::*;
use open_shen_ecs::seam::Avatar;
use open_shen_proto::game::SnezhnayaTrainState;
use open_shen_proto::game::ability_invoke_entry::AbilityData;
use open_shen_resources::ConfigAction;
use open_shen_types::Uid;
use open_shen_world_combat::original_player;
use tracing::debug;

use crate::exec::{ExecCtx, ExecError};

/// A player called their train.
///
/// World-gadget brings it where `state` says, if it says.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerTrainCalled {
    pub uid: Uid,
    pub state: Option<SnezhnayaTrainState>,
}

impl Event for PlayerTrainCalled {}

/// Post-3.4: 7.2 runs it on the caller's avatar, `CurLocalAvatar`.
pub(super) fn call_player_snezhnaya_train(
    world: &mut World,
    ctx: &ExecCtx,
    _: &ConfigAction,
) -> Result<(), ExecError> {
    let caller = world
        .get::<Avatar>(ctx.target)
        .and_then(|_| original_player(world, ctx.target))
        .filter(|&uid| ctx.sender == Some(uid));
    let Some(uid) = caller else {
        debug!("{}: train called by no avatar of the sender", ctx.target);
        return Ok(());
    };

    let AbilityData::AbilityActionCallPlayerSnezhnayaTrain(call) = ctx.payload else {
        return Ok(());
    };
    let Some(state) = &call.train_state else {
        return Ok(());
    };

    emit(world, PlayerTrainCalled { uid, state: Some(state.clone()) });

    Ok(())
}

#[cfg(test)]
mod tests {
    use open_shen_proto::game::ability_invoke_entry::AbilityData;
    use open_shen_proto::game::{AbilityActionCallPlayerSnezhnayaTrain, SnezhnayaTrainState};
    use open_shen_resources::{ActionKind, ActionParams};
    use open_shen_types::Vec3;
    use open_shen_world_scene::enter::ScenePresence;

    use super::*;
    use crate::exec::testing::{Stage, action, on_added};
    use crate::testing::{GUEST, OWNER};

    /// `OWNER` invokes the call on `entity`, aimed at `target`, with `payload`.
    fn called_with(
        stage: &mut Stage,
        entity: Entity,
        target: Option<Entity>,
        payload: AbilityData,
    ) -> Vec<PlayerTrainCalled> {
        let site = action(ActionKind::CallPlayerSnezhnayaTrain, ActionParams::None);
        let id = stage.ability(entity, vec![(on_added(1), site)], &[]);
        stage.invoke(entity, id, on_added(1), target, payload);

        stage.harness.events::<PlayerTrainCalled>()
    }

    fn called(stage: &mut Stage, entity: Entity, target: Option<Entity>) -> Vec<PlayerTrainCalled> {
        called_with(stage, entity, target, AbilityData::default())
    }

    #[test]
    fn a_train_call_without_a_state_cannot_impersonate_a_console_call() {
        let mut stage = Stage::new(&[]);
        let avatar = stage.avatar;

        assert!(called(&mut stage, avatar, None).is_empty());
    }

    #[test]
    fn a_train_call_carries_the_invokes_train_state() {
        let mut stage = Stage::new(&[]);
        let avatar = stage.avatar;
        let state = SnezhnayaTrainState {
            route_id: 371200008,
            point_index: 3,
            ..SnezhnayaTrainState::default()
        };

        let body = AbilityActionCallPlayerSnezhnayaTrain {
            train_state: Some(state.clone()),
            ..AbilityActionCallPlayerSnezhnayaTrain::default()
        };

        let payload = AbilityData::AbilityActionCallPlayerSnezhnayaTrain(body);

        let called = called_with(&mut stage, avatar, None, payload);

        let expected = PlayerTrainCalled { uid: OWNER, state: Some(state) };
        assert_eq!(called, [expected]);
    }

    #[test]
    fn a_train_call_on_a_peers_avatar_names_nobody() {
        let mut stage = Stage::new(&[]);
        let player = stage.harness.player(OWNER);
        let scene = stage
            .harness
            .world
            .get::<ScenePresence>(player)
            .unwrap()
            .scene;
        let peer = stage.harness.enter(GUEST, scene, Vec3::ZERO);
        let avatar = stage.avatar;

        let called = called(&mut stage, avatar, Some(peer));

        assert!(called.is_empty());
    }

    #[test]
    fn a_train_call_on_no_avatar_names_nobody() {
        let mut stage = Stage::new(&[]);
        let monster = stage.monster;

        let called = called(&mut stage, monster, None);

        assert!(called.is_empty());
    }
}
