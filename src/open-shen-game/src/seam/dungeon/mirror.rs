//! Crossings between a story mirror, its interiors and the trial rooms.

use open_shen_ecs::prelude::*;
use open_shen_player_core::scene_progress::is_point_unlocked;
use open_shen_player_core::team::facts::WorldFacts;
use open_shen_player_quest::QuestScripts;
use open_shen_player_quest::state::{QuestBook, QuestState};
use open_shen_resources::{
    QuestContent, QuestContentType, QuestExecType, ScenePoint, ScenePointKind, SubQuestRow,
};
use open_shen_types::{DungeonId, GadgetId, GroupId, QuestId, Retcode, SceneId, SceneType};
use open_shen_world_dungeon::def::{DungeonKind, Involve};
use open_shen_world_dungeon::instance::DungeonPhase;
use open_shen_world_dungeon::{
    DungeonDef, DungeonOutcome, DungeonScene, EnterPlan, EntryLead, QuitReason, ReturnPoint, quit,
};
use open_shen_world_gadget::interact::worktop::WorktopSelected;
use open_shen_world_scene::enter::{ScenePresence, can_transfer};
use open_shen_world_scene::kind::SceneKind;
use tracing::debug;

use super::{
    Crossing, Door, check_exists, continue_checked, enter_checked, own_world, place_in_dungeon,
    plan_from, story_crossing,
};

const STORY_PANEL: GadgetId = GadgetId(70360286);
const TRAVEL_OPTION: u32 = 4005;

pub(super) fn story_room(kind: &DungeonKind) -> bool {
    *kind == DungeonKind::Plot
        || matches!(kind, DungeonKind::Other(name) if matches!(name.as_str(), "DUNGEON_BIGWORLD_MIRROR" | "DUNGEON_PLOT_NEFER_CHESS"))
}

fn names_scene(goal: &QuestContent, scene: SceneId) -> bool {
    goal.kind.known() == Some(QuestContentType::PresentAtSpecificScene)
        && goal.params == [i64::from(scene.0), 0]
}

fn allows(panel: &ScenePoint, row: &SubQuestRow, dungeon: DungeonId, scene: SceneId) -> bool {
    if !panel.forbid_simple_unlock {
        return panel.remove_entity_if_locked
            && !panel.unlocked
            && panel.is_single_entry_for(dungeon);
    }

    if panel.kind != ScenePointKind::DungeonEntry
        || !panel.dungeon_random_list.is_empty()
        || !panel.dungeon_roster_list.is_empty()
    {
        return false;
    }

    match &panel.dungeon_ids[..] {
        [only] => *only == dungeon,
        [a, b] if a != b && (*a == dungeon || *b == dungeon) => {
            matches!(&row.finish_cond[..], [goal] if names_scene(goal, scene))
        }
        _ => false,
    }
}

fn active_door(row: &SubQuestRow) -> Option<Door> {
    let open = row.accept.as_ref()?.begin_exec.last()?;
    let close = row.finish_exec.last()?;

    Door::paired(open, close)
}

fn landing(world: &World, row: &SubQuestRow, destination: &DungeonDef) -> Option<Crossing> {
    let script = world
        .get_resource::<QuestScripts>()?
        .parents()
        .get(&row.main)?;
    let points = script
        .quest
        .get(&row.id)
        .into_iter()
        .flat_map(|step| &step.enter_dungeon_points);
    let mut arrivals = points.filter(|point| point.dungeon_id == destination.id);
    if let Some(first) = arrivals.next() {
        let at = place_in_dungeon(world, first)?;
        if arrivals.any(|point| place_in_dungeon(world, point) != Some(at)) {
            return None;
        }

        return Some(Crossing::At(at));
    }

    row.finish_cond
        .iter()
        .any(|goal| names_scene(goal, destination.scene_id))
        .then_some(Crossing::Entrance)
}

pub(super) fn crossing(
    world: &World,
    player: Entity,
    plan: &EnterPlan,
    destination: &DungeonDef,
    requested: Option<QuestId>,
) -> Option<Crossing> {
    let (scene, point) = plan.entry_point?;
    let data = &world.resource::<GameData>().0;
    let panel = data.scene().points.get(&scene)?.get(point)?;
    let book = world.get::<QuestBook>(player)?;
    let mut steps = book.quests().filter_map(|quest| {
        if quest.state != QuestState::Unfinished {
            return None;
        }
        let row = data.quest().subs.get(quest.id)?;

        (active_door(row) == Some(Door { scene, point })).then_some(row)
    });
    let row = steps.next()?;
    if steps.next().is_some() || !allows(panel, row, destination.id, destination.scene_id) {
        return None;
    }

    let arrival = landing(world, row, destination)?;
    if let Some(pos) = plan.arrival {
        let Crossing::At(at) = arrival else {
            return None;
        };
        if requested != Some(row.id) || pos != (at.pos, at.rot) {
            return None;
        }
    }

    Some(arrival)
}

/// The board's return door names a dungeon row whose scene is actually the lobby room.
pub(super) fn return_room(world: &World, dungeon: DungeonId) -> Option<SceneId> {
    let data = &world.resource::<GameData>().0;
    let scene = data.dungeon().dungeons.get(dungeon)?.scene_id;

    (data.scene().scenes.get(scene)?.scene_type == SceneType::Room).then_some(scene)
}

pub(super) fn leave_for_room(
    world: &mut World,
    player: Entity,
    room: SceneId,
) -> Result<(), Retcode> {
    let refused = Retcode::DUNGEON_ENTER_FAIL;
    let uid = world.get::<PlayerUid>(player).ok_or(refused)?.0;
    let presence = world.get::<ScenePresence>(player).ok_or(refused)?;
    let run = world.get::<DungeonScene>(presence.scene).ok_or(refused)?;
    let back = world.get::<ReturnPoint>(player).ok_or(refused)?;
    if run.creator != uid
        || run.players != [uid]
        || run.phase != DungeonPhase::Settled(DungeonOutcome::Success)
        || run.entry_point.is_none_or(|(scene, _)| scene != room)
        || back.scene_id != room
        || run.quit_to.is_some()
        || run.def.pass_jump.is_some()
    {
        return Err(refused);
    }

    can_transfer(world, player)?;
    quit(world, player, QuitReason::Client).map_err(|error| error.retcode())
}

fn manual_route(row: &SubQuestRow, group: GroupId) -> Option<Door> {
    let [.., register, _] = &row.accept.as_ref()?.begin_exec[..] else {
        return None;
    };
    let [.., remove, _] = &row.finish_exec[..] else {
        return None;
    };
    let [id] = &register.params[..] else {
        return None;
    };
    if register.kind.known() != Some(QuestExecType::RegisterDynamicGroupOnly)
        || remove.kind.known() != Some(QuestExecType::UnregisterDynamicGroup)
        || remove.params != register.params
        || id.parse::<u32>().ok()? != group.0
    {
        return None;
    }

    active_door(row)
}

/// The point supplies a return position, not a public list of dungeons.
fn quest_only_entry(panel: &ScenePoint, door: Door, row: &SubQuestRow) -> Option<DungeonId> {
    let [entry] = row.finish_cond.as_slice() else {
        return None;
    };
    let [dungeon, point] = entry.params.as_slice() else {
        return None;
    };
    if panel.kind != ScenePointKind::DungeonEntry
        || !panel.forbid_simple_unlock
        || !panel.remove_entity_if_locked
        || panel.unlocked
        || !panel.dungeon_ids.is_empty()
        || !panel.dungeon_random_list.is_empty()
        || !panel.dungeon_roster_list.is_empty()
        || entry.kind.known() != Some(QuestContentType::EnterDungeon)
        || *point != i64::from(door.point.0)
        || entry.param_str.parse::<u32>().ok()? != door.scene.0
    {
        return None;
    }

    Some(DungeonId(u32::try_from(*dungeon).ok()?))
}

enum Travel {
    Enter(EnterPlan),
    Continue(EnterPlan),
}

fn world_entry(world: &World, player: Entity, door: Door, dungeon: DungeonId) -> Option<Travel> {
    let def = DungeonDef::resolve(world.resource::<GameData>(), dungeon).ok()?;
    if def.kind != DungeonKind::Plot
        || def.involve != Involve::OnlySingle
        || WorldFacts::of(world, player).in_mp()
        || !is_point_unlocked(world, player, door.scene, door.point)
    {
        return None;
    }

    check_exists(world, player, dungeon, door.point).ok()?;
    can_transfer(world, player).ok()?;

    Some(Travel::Enter(plan_from(world, player, dungeon, door.point)))
}

fn manual_plan(world: &World, player: Entity, press: &WorktopSelected) -> Option<Travel> {
    let quest = QuestId(press.config_id.0);
    let live = world.get::<QuestBook>(player)?.quest(quest)?;
    let data = &world.resource::<GameData>().0;
    let row = data.quest().subs.get(quest)?;
    let door = manual_route(row, press.group_id)?;
    let presence = world.get::<ScenePresence>(player)?;
    if live.state != QuestState::Unfinished || presence.scene_id != door.scene {
        return None;
    }

    let panel = data.scene().points.get(&door.scene)?.get(door.point)?;
    if presence.kind == SceneKind::BigWorld && own_world(world, press.uid) {
        return world_entry(world, player, door, quest_only_entry(panel, door, row)?);
    }

    let [dungeon] = panel.dungeon_ids[..] else {
        return None;
    };
    check_exists(world, player, dungeon, door.point).ok()?;
    let mut plan = plan_from(world, player, dungeon, door.point);
    if let Crossing::At(at) = story_crossing(world, player, &plan, Some(quest))? {
        plan.arrival = Some((at.pos, at.rot));
    }

    Some(Travel::Continue(plan))
}

/// A local worktop can operate an otherwise non-interactive door, not finish its quest.
pub(super) fn use_story_panel(world: &mut World, press: &WorktopSelected) {
    if press.option != TRAVEL_OPTION || press.gadget_id != STORY_PANEL {
        return;
    }

    let Some(player) = world.resource::<PlayerIndex>().get(press.uid) else {
        return;
    };
    let result = match manual_plan(world, player, press) {
        Some(Travel::Enter(plan)) => {
            enter_checked(world, player, plan, EntryLead::Owner).map(|_| ())
        }
        Some(Travel::Continue(plan)) => continue_checked(world, player, plan),
        None => return,
    };

    if let Err(code) = result {
        debug!("story door {} refused: {code:?}", press.config_id);
    }
}

#[cfg(test)]
mod tests {
    use open_shen_resources::{QuestContent, QuestContentType, ScenePointKind, TypeName};

    use super::*;

    #[test]
    fn a_quest_only_worktop_requires_the_single_named_entrance() {
        use open_shen_types::PointId;

        let door = Door { scene: SceneId(3), point: PointId(461) };
        let mut panel = ScenePoint {
            kind: ScenePointKind::DungeonEntry,
            forbid_simple_unlock: true,
            remove_entity_if_locked: true,
            ..Default::default()
        };
        let mut row = SubQuestRow {
            finish_cond: vec![QuestContent {
                kind: TypeName::Known(QuestContentType::EnterDungeon),
                params: vec![1126, 461],
                param_str: "3".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        assert_eq!(quest_only_entry(&panel, door, &row), Some(DungeonId(1126)));
        let other = Door { point: PointId(462), ..door };
        assert_eq!(quest_only_entry(&panel, other, &row), None);
        let room = Door { scene: SceneId(1075), ..door };
        assert_eq!(quest_only_entry(&panel, room, &row), None);
        panel.dungeon_random_list.push(1);
        assert_eq!(quest_only_entry(&panel, door, &row), None);
        panel.dungeon_random_list.clear();
        panel.dungeon_ids.push(DungeonId(1126));
        assert_eq!(quest_only_entry(&panel, door, &row), None);
        panel.dungeon_ids.clear();
        row.finish_cond.clear();
        assert_eq!(quest_only_entry(&panel, door, &row), None);
    }

    #[test]
    fn a_manual_transfer_needs_matching_group_and_door_lifetimes() {
        use open_shen_resources::{AcceptData, LogicType, OverlaySource, QuestExec, QuestExecType};
        use open_shen_types::PointId;

        let action = |kind, args: &[&str]| QuestExec {
            kind: TypeName::Known(kind),
            params: args.iter().copied().map(Into::into).collect(),
        };
        let mut row = SubQuestRow {
            accept: Some(AcceptData {
                cond_comb: LogicType::None,
                conds: vec![],
                begin_exec: vec![
                    action(QuestExecType::RegisterDynamicGroupOnly, &["90"]),
                    action(QuestExecType::UnlockPoint, &["18", "7"]),
                ],
                source: OverlaySource::Inferred,
            }),
            finish_exec: vec![
                action(QuestExecType::UnregisterDynamicGroup, &["90"]),
                action(QuestExecType::LockPoint, &["18", "7"]),
            ],
            ..Default::default()
        };
        let door = Door { scene: SceneId(18), point: PointId(7) };

        assert_eq!(manual_route(&row, GroupId(90)), Some(door));
        assert_eq!(manual_route(&row, GroupId(91)), None);
        row.finish_exec[0].params[0] = "91".into();
        assert_eq!(manual_route(&row, GroupId(90)), None);
        row.finish_exec.remove(0);
        assert_eq!(manual_route(&row, GroupId(90)), None);
    }

    #[test]
    fn the_chess_story_room_is_not_an_arbitrary_activity_room() {
        let chess = DungeonKind::Other("DUNGEON_PLOT_NEFER_CHESS".into());
        let festival = DungeonKind::Other("DUNGEON_QUEST_BOMBER".into());
        assert!(story_room(&chess));
        assert!(!story_room(&festival));
    }

    #[test]
    fn an_older_hidden_door_needs_a_single_fixed_destination() {
        let room = DungeonId(10);
        let scene = SceneId(30);
        let row = SubQuestRow::default();
        let mut panel = ScenePoint {
            kind: ScenePointKind::DungeonEntry,
            remove_entity_if_locked: true,
            dungeon_ids: vec![room],
            ..Default::default()
        };

        assert!(allows(&panel, &row, room, scene));
        panel.unlocked = true;
        assert!(!allows(&panel, &row, room, scene));
        panel.unlocked = false;
        panel.dungeon_ids.push(DungeonId(11));
        assert!(!allows(&panel, &row, room, scene));
    }

    #[test]
    fn a_shared_door_only_admits_the_exact_scene_of_a_single_goal() {
        let race = DungeonId(10);
        let trial = DungeonId(11);
        let scene = SceneId(30);
        let mut panel = ScenePoint {
            kind: ScenePointKind::DungeonEntry,
            forbid_simple_unlock: true,
            dungeon_ids: vec![race, trial],
            ..Default::default()
        };
        let goal = QuestContent {
            kind: TypeName::Known(QuestContentType::PresentAtSpecificScene),
            params: vec![i64::from(scene.0), 0],
            ..Default::default()
        };
        let mut row = SubQuestRow {
            finish_cond: vec![goal.clone()],
            ..Default::default()
        };

        assert!(allows(&panel, &row, race, scene));
        assert!(!allows(&panel, &row, trial, SceneId(31)));
        assert!(!allows(&panel, &row, DungeonId(12), scene));
        row.finish_cond.push(goal);
        assert!(!allows(&panel, &row, race, scene));
        row.finish_cond.pop();
        panel.dungeon_random_list.push(1);
        assert!(!allows(&panel, &row, race, scene));
    }

    #[test]
    fn a_talk_placement_cannot_choose_between_multiple_rooms() {
        let room = DungeonId(10);
        let scene = SceneId(30);
        let mut panel = ScenePoint {
            kind: ScenePointKind::DungeonEntry,
            forbid_simple_unlock: true,
            dungeon_ids: vec![room],
            ..Default::default()
        };
        let row = SubQuestRow {
            finish_cond: vec![QuestContent {
                kind: TypeName::Known(QuestContentType::CompleteTalk),
                params: vec![42, 0],
                ..Default::default()
            }],
            ..Default::default()
        };

        assert!(allows(&panel, &row, room, scene));
        panel.forbid_simple_unlock = false;
        assert!(!allows(&panel, &row, room, scene));
        panel.forbid_simple_unlock = true;
        panel.dungeon_ids.push(DungeonId(11));
        assert!(!allows(&panel, &row, room, scene));
    }
}
