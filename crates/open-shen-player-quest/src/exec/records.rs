//! Post-3.4 execs on player records with no system on main, and `OPEN_BORED`.

use open_shen_ecs::prelude::*;
use open_shen_player_core::avatar::{self, CostumeId};
use open_shen_player_core::team::counters;
use open_shen_resources::QuestExec;
use open_shen_types::{AvatarId, Retcode, SceneId, Uid};

use super::{ExecCx, ExecError, ExecParams};
use crate::content::ContentEvent;
use crate::exec::state::{ExecState, exec_state};
use crate::intent::ChangeCurrentAvatar;
use crate::trigger::update;

/// `["4004", "10106,10102"]`: a `QuestEventsConfigData` event, then the entries it unlocks.
pub(super) fn unlock_events_item(cx: &mut ExecCx, exec: &QuestExec) -> Result<(), ExecError> {
    unlock_events_item_of(cx.world, cx.player, ExecParams::of(exec))
}

/// Shared with the talk exec of the same name and params.
pub(crate) fn unlock_events_item_of(
    world: &mut World,
    player: Entity,
    params: ExecParams,
) -> Result<(), ExecError> {
    let event = params.u32(0)?;
    let entries = params.list(1, &[','])?;

    let mut state = exec_state(world, player);
    for entry in entries {
        state.events_items.insert((event, entry));
    }

    update(world, player, ContentEvent::ExecState);

    Ok(())
}

/// No 7.2 row.
///
/// An avatar id, whose team member the world makes current as a `ChangeAvatarReq`.
pub(super) fn change_current_avatar(cx: &mut ExecCx, exec: &QuestExec) -> Result<(), ExecError> {
    let change = ChangeCurrentAvatar {
        uid: cx.uid,
        avatar_id: AvatarId(ExecParams::of(exec).u32(0)?),
    };
    request(cx.world, change);

    Ok(())
}

pub(super) fn activate_free_moon_phase(cx: &mut ExecCx, _: &QuestExec) -> Result<(), ExecError> {
    counters::activate_free_moon_phase(cx.world, cx.player);
    Ok(())
}

pub(super) fn unlock_tps_avatar(cx: &mut ExecCx, exec: &QuestExec) -> Result<(), ExecError> {
    if let Some(index) = exec.params.iter().position(|value| !value.is_empty()) {
        return Err(ExecParams::of(exec).bad(index, "no arguments"));
    }

    avatar::unlock_tps_avatar(cx.world, cx.player).map_err(ExecError::Refused)?;
    super::field_shooter(cx.world, cx.player, Some(cx.quest));

    Ok(())
}

pub(super) fn change_avatar_costume(cx: &mut ExecCx, exec: &QuestExec) -> Result<(), ExecError> {
    let params = ExecParams::of(exec);
    let avatar_id = AvatarId(params.u32(0)?);
    let costume = CostumeId(params.u32(1)?);
    let guid = avatar::by_id(cx.world, cx.player, avatar_id)
        .and_then(|avatar| cx.world.get::<ObjectGuid>(avatar))
        .ok_or(ExecError::Refused(Retcode::AVATAR_ID_ERROR))?;

    avatar::wear_quest_costume(cx.world, cx.player, guid.0, costume)
        .map_err(|code| ExecError::Refused(Retcode(code.0)))
}

#[derive(Clone, Copy, Debug)]
pub struct TrainFigureChanged {
    pub uid: Uid,
    pub scene_id: SceneId,
}

impl Event for TrainFigureChanged {}

impl ExecState {
    pub fn train_figures(&self, scene: SceneId) -> impl Iterator<Item = (&str, bool)> {
        self.scene_vars
            .iter()
            .filter_map(move |((id, key), &value)| {
                let slot = key.strip_prefix(FIGURE_PREFIX)?;
                let valid = slot.len() == 2 && slot.parse().is_ok_and(|id| FIGURES.contains(&id));
                (*id == scene && valid).then_some((key.as_ref(), value != 0))
            })
    }
}

const FIGURE_PREFIX: &str = "SGV_TrainCollection_";
// The player train declares exactly these numbered server globals.
const FIGURES: std::ops::RangeInclusive<u32> = 1..=12;

pub(crate) fn train_figure_key(exec: &QuestExec) -> Result<Box<str>, ExecError> {
    let params = ExecParams::of(exec);
    let slot = params.u32(1)?;
    if !FIGURES.contains(&slot) {
        return Err(params.bad(1, "a declared train figure slot"));
    }

    Ok(format!("{FIGURE_PREFIX}{slot:02}").into_boxed_str())
}

pub(super) fn change_train_figure(cx: &mut ExecCx, exec: &QuestExec) -> Result<(), ExecError> {
    let params = ExecParams::of(exec);
    let scene_id = SceneId(params.u32(0)?);
    let name = train_figure_key(exec)?;
    let value = i32::from(params.flag(2)?);
    let old = exec_state(cx.world, cx.player)
        .scene_vars
        .insert((scene_id, name), value);
    if old != Some(value) {
        emit(cx.world, TrainFigureChanged { uid: cx.uid, scene_id });
    }

    Ok(())
}

/// No 7.2 row.
///
/// Agent pick: the quest checks of the exec's own parent quest.
pub(super) fn clear_quest_check_data(cx: &mut ExecCx, _: &QuestExec) -> Result<(), ExecError> {
    crate::pages::check::clear(cx.world, cx.player, cx.main);
    Ok(())
}

/// The bored play the switch enables is not built.
pub(super) fn open_bored(cx: &mut ExecCx, _: &QuestExec) -> Result<(), ExecError> {
    exec_state(cx.world, cx.player).bored_open = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::api;
    use crate::exec::state::ExecState;
    use crate::gate::Gate;
    use crate::ops::{AcceptSource, QuestOp};
    use crate::state::QuestState;
    use crate::testing::{EVENTS_QUEST, Harness, MAIN, QUEST, UID, run_exec};

    fn state(harness: &Harness) -> ExecState {
        harness
            .world
            .get::<ExecState>(harness.player)
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn unlocking_events_items_records_the_event_and_each_listed_entry() {
        let mut harness = Harness::new();

        run_exec(
            &mut harness,
            QUEST,
            MAIN,
            unlock_events_item,
            &["4001", "10107"],
        )
        .unwrap();
        run_exec(
            &mut harness,
            QUEST,
            MAIN,
            unlock_events_item,
            &["4004", "10107"],
        )
        .unwrap();
        run_exec(
            &mut harness,
            QUEST,
            MAIN,
            unlock_events_item,
            &["4001", "10107"],
        )
        .unwrap();
        run_exec(
            &mut harness,
            QUEST,
            MAIN,
            unlock_events_item,
            &["4004", "10106,10102"],
        )
        .unwrap();
        let short = run_exec(&mut harness, QUEST, MAIN, unlock_events_item, &["4001"]);

        let wanted = BTreeSet::from([(4001, 10107), (4004, 10102), (4004, 10106), (4004, 10107)]);
        assert_eq!(state(&harness).events_items, wanted);
        assert!(matches!(short, Err(ExecError::MissingParam { index: 1 })));
    }

    #[test]
    fn unlocking_the_last_listed_events_item_finishes_the_step_waiting_on_them() {
        let mut harness = Harness::new();
        harness.push(QuestOp::Accept {
            quest: EVENTS_QUEST,
            source: AcceptSource::Gm,
            gate: Gate::Honour,
        });

        let unlock = unlock_events_item;

        run_exec(&mut harness, QUEST, MAIN, unlock, &["4004", "10101"]).unwrap();
        let waiting = api::state(&harness.world, harness.player, EVENTS_QUEST);
        run_exec(&mut harness, QUEST, MAIN, unlock, &["4004", "10107"]).unwrap();

        assert_eq!(waiting, QuestState::Unfinished);
        assert_eq!(
            api::state(&harness.world, harness.player, EVENTS_QUEST),
            QuestState::Finished
        );
    }

    #[test]
    fn change_current_avatar_asks_for_the_avatar_by_id() {
        let mut harness = Harness::new();

        run_exec(
            &mut harness,
            QUEST,
            MAIN,
            change_current_avatar,
            &["10000005"],
        )
        .unwrap();
        let bad = run_exec(
            &mut harness,
            QUEST,
            MAIN,
            change_current_avatar,
            &["lumine"],
        );

        let change = ChangeCurrentAvatar { uid: UID, avatar_id: AvatarId(10000005) };
        assert_eq!(harness.intents(), [format!("{change:?}")]);
        assert!(matches!(bad, Err(ExecError::BadParam { index: 0, .. })));
    }

    #[test]
    fn train_figure_writes_only_the_selected_scenes_declared_slot() {
        let mut harness = Harness::new();
        for args in [["3", "0", "1"], ["3", "13", "1"], ["3", "2", "3"]] {
            assert!(run_exec(&mut harness, QUEST, MAIN, change_train_figure, &args).is_err());
        }
        assert_eq!(state(&harness), ExecState::default());

        let params = ["3", "2", "1"];
        run_exec(&mut harness, QUEST, MAIN, change_train_figure, &params).unwrap();
        let saved = state(&harness);
        let key = (SceneId(3), "SGV_TrainCollection_02".into());
        assert_eq!(saved.scene_vars, [(key, 1)].into());
        assert_eq!(saved.train_figures(SceneId(4)).next(), None);
        assert_eq!(
            saved.train_figures(SceneId(3)).collect::<Vec<_>>(),
            [("SGV_TrainCollection_02", true)]
        );
    }

    #[test]
    fn open_bored_switches_the_bored_play_on() {
        let mut harness = Harness::new();

        run_exec(&mut harness, QUEST, MAIN, open_bored, &["1"]).unwrap();

        assert!(state(&harness).bored_open);
    }
}
