//! The post-3.4 mirror team execs, built on assumed readings: a quest lends a locked team.

use open_shen_ecs::prelude::*;
use open_shen_player_core::avatar::{
    self,
    trial::{self, DelNotify, GrantMode, TrialAvatar, TrialId},
};
use open_shen_player_core::team::{lock, specified};
use open_shen_resources::{QuestExec, QuestExecType, ResourcePack, SubQuestRow};
use open_shen_types::{AvatarId, DungeonId, Guid, MainQuestId, QuestId, Retcode};

use super::grant_all_and_lock;
use crate::exec::{ExecCx, ExecError, ExecParams};
use crate::state::{ParentQuestState, QuestBook, QuestState};
use crate::{WorldReads, api, tables};

/// The held mirror team and the main that lent it.
///
/// Unsaved, as the quest lock it holds.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
struct MirrorTeamLoan {
    main: MainQuestId,
    dungeon: Option<DungeonId>,
    trials: Vec<TrialId>,
}

/// `"10035,10031;10035,10032"`: the list naming an owned traveler is lent.
///
/// `0` locks the team.
pub(in crate::exec) fn lock_mirror_avatar_team(
    cx: &mut ExecCx,
    exec: &QuestExec,
) -> Result<(), ExecError> {
    let lists = trial_lists(exec)?;
    if lists.as_slice() == [vec![TrialId(0)]] {
        release(cx.world, cx.player, DelNotify::Send);
        return lock_team_as_it_stands(cx);
    }

    lend(cx, &lists, None)
}

fn lend(
    cx: &mut ExecCx,
    lists: &[Vec<TrialId>],
    dungeon: Option<DungeonId>,
) -> Result<(), ExecError> {
    let data = tables(cx.world);
    let avatar_of = |trial_id: TrialId| {
        let row = data.avatar().trials.get(trial_id.0)?;
        Some(row.avatar_id())
    };

    let owns = |avatar_id| avatar::by_id(cx.world, cx.player, avatar_id).is_some();
    let lent = pick_list(lists, avatar_of, owns)
        .unwrap_or_default()
        .to_vec();
    if lent.is_empty() || lent.iter().any(|&id| avatar_of(id).is_none()) {
        return Err(ExecError::Refused(Retcode::NOT_FOUND_CONFIG));
    }

    release(cx.world, cx.player, DelNotify::Send);
    grant_all_and_lock(cx, lent.iter().copied(), GrantMode::Compare)?;
    let loan = MirrorTeamLoan { main: cx.main, dungeon, trials: lent };
    cx.world.entity_mut(cx.player).insert(loan);

    Ok(())
}

/// Releases the mirror team its own main lent.
///
/// Another main's loan or a 3.4 lock stays.
pub(in crate::exec) fn unlock_mirror_avatar_team(
    cx: &mut ExecCx,
    _: &QuestExec,
) -> Result<(), ExecError> {
    release_lent_by(cx.world, cx.player, cx.main);
    Ok(())
}

pub(in crate::exec) fn lock_dungeon_mirror_avatar_team(
    cx: &mut ExecCx,
    exec: &QuestExec,
) -> Result<(), ExecError> {
    let dungeon = DungeonId(ExecParams::of(exec).u32(4)?);
    if dungeon.0 == 0
        || (WorldReads::of(cx.world).cur_dungeon)(cx.world, cx.player) != Some(dungeon)
    {
        return Err(ExecError::Refused(Retcode::FAIL));
    }

    let lists = trial_lists(exec)?;
    lend(cx, &lists, Some(dungeon))
}

fn shooting_release<'a>(
    data: &'a ResourcePack,
    start: &SubQuestRow,
    dungeon: DungeonId,
) -> Option<&'a SubQuestRow> {
    let quests = data.quest();
    let mut releases = quests
        .subs_of(start.main)
        .iter()
        .filter_map(|&id| quests.subs.get(id))
        .filter(|row| row.order > start.order)
        .filter(|row| {
            row.finish_exec.iter().any(|exec| {
                exec.kind.known() == Some(QuestExecType::UnlockDungeonMirrorAvatarTeam)
                    && matches!(&exec.params[..], [id] if id.parse().ok() == Some(dungeon.0))
            })
        });
    let release = releases.next()?;

    releases.next().is_none().then_some(release)
}

fn in_lesson(
    book: &QuestBook,
    data: &ResourcePack,
    start: &SubQuestRow,
    end: &SubQuestRow,
) -> bool {
    book.quests()
        .filter(|q| q.main == start.main && q.state == QuestState::Unfinished)
        .filter_map(|q| data.quest().subs.get(q.id))
        .any(|row| start.order < row.order && row.order <= end.order)
}

fn shooting_loan(
    world: &World,
    player: Entity,
    unlocked: Option<QuestId>,
) -> Option<MirrorTeamLoan> {
    let reads = WorldReads::of(world);
    let dungeon = (reads.cur_dungeon)(world, player)?;
    let data = &world.resource::<GameData>().0;
    let room = data.try_dungeon()?.dungeons.get(dungeon)?;
    if room.involve_type != "INVOLVE_ONLY_SINGLE"
        || room.dungeon_type != "DUNGEON_PLOT"
        || (reads.cur_scene)(world, player) != Some(room.scene_id)
    {
        return None;
    }

    let book = world.get::<QuestBook>(player)?;
    let mut lessons = book.quests().filter_map(|step| {
        if step.state != QuestState::Finished || unlocked.is_some_and(|id| id != step.id) {
            return None;
        }

        let row = data.quest().subs.get(step.id)?;
        if !row
            .finish_exec
            .iter()
            .any(|exec| exec.kind.known() == Some(QuestExecType::UnlockTpsAvatar))
        {
            return None;
        }

        let end = shooting_release(data, row, dungeon)?;
        if book
            .quest(end.id)
            .is_some_and(|q| q.state == QuestState::Finished)
        {
            return None;
        }

        // At unlock the next objective has not yet been accepted. On return it must be live.
        let playing = unlocked.is_some() || in_lesson(book, data, row, end);
        playing.then_some(row.main)
    });
    let main = lessons.next()?;

    lessons.next().is_none().then(|| MirrorTeamLoan {
        main,
        dungeon: Some(dungeon),
        trials: Vec::new(),
    })
}

pub(crate) fn field_shooter(world: &mut World, player: Entity, unlocked: Option<QuestId>) {
    if lock::is_locked(world, player) || specified::is_specified(world, player) {
        return;
    }

    let Ok(id) = avatar::tps_avatar_id(world, player) else {
        return;
    };
    let Some(guid) = avatar::by_id(world, player, id)
        .and_then(|entity| world.get::<ObjectGuid>(entity))
        .copied()
    else {
        return;
    };
    let Some(loan) = shooting_loan(world, player, unlocked) else {
        return;
    };
    if let Err(code) = lock::lock_guids(world, player, &[guid.0]) {
        tracing::warn!(?code, "could not field the shooting traveler");
        return;
    }

    world.entity_mut(player).insert(loan);
}

pub(crate) fn release_dungeon_loan(world: &mut World, player: Entity, failed: Option<DungeonId>) {
    let Some(dungeon) = world
        .get::<MirrorTeamLoan>(player)
        .and_then(|held| held.dungeon)
    else {
        return;
    };
    let left = (WorldReads::of(world).cur_dungeon)(world, player) != Some(dungeon);
    if left || failed == Some(dungeon) {
        release(world, player, DelNotify::Send);
    }
}

/// Plain mirror loans from earlier packs have no dungeon field.
pub(in crate::exec) fn unlock_dungeon_mirror_avatar_team(
    cx: &mut ExecCx,
    exec: &QuestExec,
) -> Result<(), ExecError> {
    let dungeon = DungeonId(ExecParams::of(exec).u32(0)?);
    let loan = cx.world.get::<MirrorTeamLoan>(cx.player);
    if loan
        .and_then(|held| held.dungeon)
        .is_none_or(|id| id == dungeon)
    {
        release_lent_by(cx.world, cx.player, cx.main);
    }

    Ok(())
}

/// Widens the parent cancel's unlock: a loan ends once its main stops running.
pub(crate) fn end_loan_of_ended_main(world: &mut World, player: Entity, notify: DelNotify) {
    let Some(main) = world.get::<MirrorTeamLoan>(player).map(|loan| loan.main) else {
        return;
    };
    if api::parent_state(world, player, main) != Some(ParentQuestState::None) {
        release(world, player, notify);
    }
}

/// `Login`: the loan is unsaved, so every trial avatar a mirror lock lent goes with it.
pub(crate) fn clear_loan_on_login(world: &mut World, player: Entity) {
    release(world, player, DelNotify::Skip);
    let lent: Vec<TrialId> = trial::trial_avatars(world, player)
        .into_iter()
        .filter_map(|(_, avatar)| world.get::<TrialAvatar>(avatar).copied())
        .filter(|trial| lent_by_mirror(world, *trial))
        .map(|trial| trial.trial_id)
        .collect();

    for trial_id in lent {
        trial::remove(world, player, trial_id, DelNotify::Skip);
    }
}

/// The granting step holds a mirror lock naming the trial.
fn lent_by_mirror(world: &World, trial: TrialAvatar) -> bool {
    let Some(quest) = trial.grant.quest() else {
        return false;
    };

    let data = tables(world);
    let Some(row) = data.quest().subs.get(quest) else {
        return false;
    };

    let begin = row.accept.iter().flat_map(|accept| &accept.begin_exec);
    let mut execs = begin.chain(&row.finish_exec).chain(&row.fail_exec);

    execs.any(|exec| lends(exec, trial.trial_id))
}

pub(super) fn lends(exec: &QuestExec, trial_id: TrialId) -> bool {
    if !matches!(
        exec.kind.known(),
        Some(QuestExecType::LockMirrorAvatarTeam | QuestExecType::LockDungeonMirrorAvatarTeam)
    ) {
        return false;
    }

    trial_lists(exec).is_ok_and(|lists| lists.iter().flatten().any(|lent| *lent == trial_id))
}

fn trial_lists(exec: &QuestExec) -> Result<Vec<Vec<TrialId>>, ExecError> {
    let raw = exec
        .params
        .first()
        .ok_or(ExecError::MissingParam { index: 0 })?;
    let mut lists = Vec::new();
    for piece in raw.split(';') {
        let piece = [Box::from(piece)];
        let list = ExecParams::new(&piece).list(0, &[','])?;
        lists.push(list.into_iter().map(TrialId).collect());
    }

    Ok(lists)
}

/// Read after the release, so a held loan's avatars are off the team first.
fn lock_team_as_it_stands(cx: &mut ExecCx) -> Result<(), ExecError> {
    let team = cx.world.get::<ActiveTeam>(cx.player);
    let guids: Vec<Guid> = team
        .map(|team| team.avatars.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|avatar| cx.world.get::<ObjectGuid>(*avatar))
        .map(|guid| guid.0)
        .collect();

    lock::lock_guids(cx.world, cx.player, &guids)
        .map_err(|retcode| ExecError::Refused(Retcode(retcode.0)))?;
    let loan = MirrorTeamLoan { main: cx.main, dungeon: None, trials: Vec::new() };
    cx.world.entity_mut(cx.player).insert(loan);

    Ok(())
}

fn release_lent_by(world: &mut World, player: Entity, main: MainQuestId) {
    let lent_here = world
        .get::<MirrorTeamLoan>(player)
        .is_some_and(|loan| loan.main == main);
    if lent_here {
        release(world, player, DelNotify::Send);
    }
}

fn release(world: &mut World, player: Entity, notify: DelNotify) {
    let Some(loan) = world.entity_mut(player).take::<MirrorTeamLoan>() else {
        return;
    };

    for trial_id in loan.trials {
        trial::remove(world, player, trial_id, notify);
    }

    lock::unlock(world, player);
}

/// The first list with an avatar it alone names that `owns` holds, else the first list.
fn pick_list(
    lists: &[Vec<TrialId>],
    avatar_of: impl Fn(TrialId) -> Option<AvatarId>,
    owns: impl Fn(AvatarId) -> bool,
) -> Option<&[TrialId]> {
    let named: Vec<Vec<AvatarId>> = lists
        .iter()
        .map(|list| list.iter().filter_map(|trial| avatar_of(*trial)).collect())
        .collect();

    for (index, avatars) in named.iter().enumerate() {
        for avatar_id in avatars {
            let elsewhere = named
                .iter()
                .enumerate()
                .any(|(other, avatars)| other != index && avatars.contains(avatar_id));
            if !elsewhere && owns(*avatar_id) {
                return Some(&lists[index]);
            }
        }
    }

    lists.first().map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use open_shen_player_core::avatar::trial::trial_avatars;

    use super::*;
    use crate::{
        exec::EXECS,
        exec::trial::grant_trial_avatar,
        gate::Gate,
        gate::handler::Handlers,
        ops::{AcceptSource, QuestOp},
        testing::{
            Harness, MAIN, MIRROR_MAIN, MIRROR_QUEST, NEXT, QUEST, SINGLE, SINGLE_QUEST, run_exec,
        },
    };

    fn trial_guids(harness: &Harness) -> Vec<Guid> {
        let world = &harness.world;
        trial_avatars(world, harness.player)
            .into_iter()
            .map(|(_, avatar)| world.get::<ObjectGuid>(avatar).unwrap().0)
            .collect()
    }

    fn locked(harness: &Harness) -> Vec<Guid> {
        lock::locked_guids(&harness.world, harness.player)
            .map(<[Guid]>::to_vec)
            .unwrap_or_default()
    }

    #[test]
    fn a_dungeon_loan_requires_its_own_dungeon_for_both_lock_and_release() {
        let mut harness = Harness::with_live_quest();
        let run = lock_dungeon_mirror_avatar_team;
        let args = ["1,2", "1", "1", "3", "177"];
        assert!(run_exec(&mut harness, QUEST, MAIN, run, &args).is_err());
        assert!(trial_guids(&harness).is_empty());

        harness.world.insert_resource(WorldReads {
            cur_dungeon: |_, _| Some(DungeonId(177)),
            ..WorldReads::default()
        });
        run_exec(&mut harness, QUEST, MAIN, run, &args).unwrap();
        let original = locked(&harness);
        assert_eq!(original.len(), 2);

        let unlock = unlock_dungeon_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, unlock, &["178"]).unwrap();
        let bad = ["99", "1", "1", "1", "177"];
        assert!(run_exec(&mut harness, QUEST, MAIN, run, &bad).is_err());
        assert_eq!(locked(&harness), original);

        let next = ["1", "1", "1", "1", "177"];
        run_exec(&mut harness, QUEST, MAIN, run, &next).unwrap();
        assert_eq!(locked(&harness).len(), 1);
        run_exec(&mut harness, QUEST, MAIN, unlock, &["177"]).unwrap();
        assert!(locked(&harness).is_empty());
        assert!(trial_guids(&harness).is_empty());
    }

    #[test]
    fn the_mirror_lock_lends_the_listed_trials_until_the_unlock() {
        let mut harness = Harness::with_live_quest();

        let run = lock_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, run, &["1,2", "0", "1", "3"]).unwrap();
        let lent = trial_guids(&harness);
        let held = locked(&harness);
        run_exec(&mut harness, QUEST, MAIN, unlock_mirror_avatar_team, &[]).unwrap();

        assert_eq!(lent.len(), 2);
        assert_eq!(held, lent);
        assert!(trial_guids(&harness).is_empty());
        assert!(!lock::is_locked(&harness.world, harness.player));
    }

    #[test]
    fn a_zero_mirror_lock_locks_the_team_as_it_stands() {
        let mut harness = Harness::with_live_quest();
        run_exec(&mut harness, QUEST, MAIN, grant_trial_avatar, &["1"]).unwrap();
        let team = trial_guids(&harness);

        let run = lock_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, run, &["0", "0", "0", "1"]).unwrap();
        let held = locked(&harness);
        run_exec(&mut harness, QUEST, MAIN, unlock_mirror_avatar_team, &[]).unwrap();

        assert_eq!(held, team);
        assert_eq!(trial_guids(&harness), team);
        assert!(!lock::is_locked(&harness.world, harness.player));
    }

    #[test]
    fn the_mirror_unlock_leaves_a_3_4_lock_alone() {
        let mut harness = Harness::with_live_quest();
        run_exec(&mut harness, QUEST, MAIN, grant_trial_avatar, &["1"]).unwrap();
        let held = trial_guids(&harness);
        lock::lock_guids(&mut harness.world, harness.player, &held).unwrap();

        run_exec(&mut harness, QUEST, MAIN, unlock_mirror_avatar_team, &[]).unwrap();
        let dungeon = unlock_dungeon_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, dungeon, &["1345"]).unwrap();

        assert_eq!(locked(&harness), held);
    }

    #[test]
    fn the_mirror_unlocks_release_only_a_loan_their_own_main_lent() {
        let mut harness = Harness::with_live_quest();
        let dungeon = unlock_dungeon_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, lock_mirror_avatar_team, &["1"]).unwrap();

        let missing = run_exec(&mut harness, QUEST, MAIN, dungeon, &[]);
        run_exec(&mut harness, SINGLE_QUEST, SINGLE, dungeon, &["1345"]).unwrap();
        let other = unlock_mirror_avatar_team;
        run_exec(&mut harness, SINGLE_QUEST, SINGLE, other, &[]).unwrap();
        let kept = trial_guids(&harness).len();
        run_exec(&mut harness, QUEST, MAIN, dungeon, &["1345"]).unwrap();

        assert!(matches!(missing, Err(ExecError::MissingParam { index: 0 })));
        assert_eq!(kept, 1);
        assert!(trial_guids(&harness).is_empty());
        assert!(!lock::is_locked(&harness.world, harness.player));
    }

    #[test]
    fn a_mirror_loan_ends_with_the_main_that_lent_it() {
        let mut harness = Harness::with_live_quest();
        run_exec(&mut harness, QUEST, MAIN, grant_trial_avatar, &["1"]).unwrap();
        let run = lock_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, run, &["0", "0", "0", "3"]).unwrap();
        let held = lock::is_locked(&harness.world, harness.player);

        harness.push(QuestOp::Finish { quest: QUEST });
        harness.push(QuestOp::Finish { quest: NEXT });

        assert!(held);
        assert!(!lock::is_locked(&harness.world, harness.player));
    }

    #[test]
    fn a_relog_takes_back_what_a_mirror_loan_lent_so_it_can_lend_it_again() {
        let mut harness = Harness::new();
        harness.world.resource_mut::<Handlers>().execs = EXECS;
        harness.push(QuestOp::Accept {
            quest: MIRROR_QUEST,
            source: AcceptSource::Gm,
            gate: Gate::Honour,
        });

        harness.push(QuestOp::Finish { quest: MIRROR_QUEST });
        let lent = trial_guids(&harness).len();
        let player = harness.player;
        harness.world.entity_mut(player).remove::<MirrorTeamLoan>();
        lock::unlock(&mut harness.world, player);

        harness.login();
        let after_login = trial_guids(&harness).len();
        let run = lock_mirror_avatar_team;
        let again = run_exec(&mut harness, MIRROR_QUEST, MIRROR_MAIN, run, &["1"]);

        assert_eq!(lent, 1);
        assert_eq!(after_login, 0);
        assert!(again.is_ok());
        assert_eq!(trial_guids(&harness).len(), 1);
    }

    #[test]
    fn a_zero_mirror_lock_over_a_loan_that_was_the_whole_team_locks_nothing() {
        let mut harness = Harness::with_live_quest();
        let run = lock_mirror_avatar_team;
        run_exec(&mut harness, QUEST, MAIN, run, &["1"]).unwrap();

        let zero = run_exec(&mut harness, QUEST, MAIN, run, &["0"]);

        assert!(matches!(zero, Err(ExecError::Refused(Retcode::FAIL))));
        assert!(trial_guids(&harness).is_empty());
        assert!(!lock::is_locked(&harness.world, harness.player));
    }

    #[test]
    fn a_bad_mirror_list_lends_nothing() {
        let mut harness = Harness::with_live_quest();

        let bad = run_exec(&mut harness, QUEST, MAIN, lock_mirror_avatar_team, &["1,x"]);
        let missing = run_exec(&mut harness, QUEST, MAIN, lock_mirror_avatar_team, &[]);

        assert!(matches!(bad, Err(ExecError::BadParam { index: 0, .. })));
        assert!(matches!(missing, Err(ExecError::MissingParam { index: 0 })));
        assert!(trial_guids(&harness).is_empty());
    }

    #[test]
    fn the_list_naming_an_owned_avatar_no_other_list_names_is_picked() {
        let (aether, lumine, shared) = (TrialId(10031), TrialId(10032), TrialId(10035));
        let lists = [vec![shared, aether], vec![shared, lumine]];
        let avatar_of = |trial: TrialId| Some(AvatarId(trial.0));
        let owning = |owned: u32| move |avatar: AvatarId| avatar.0 == owned || avatar.0 == 10035;

        let picked = |owned| pick_list(&lists, avatar_of, owning(owned)).map(<[TrialId]>::to_vec);

        assert_eq!(picked(10032), Some(lists[1].clone()));
        assert_eq!(picked(10031), Some(lists[0].clone()));
        assert_eq!(picked(1), Some(lists[0].clone()));
        assert_eq!(pick_list(&[], avatar_of, owning(1)), None);
    }
}
