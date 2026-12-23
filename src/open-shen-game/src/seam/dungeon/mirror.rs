//! Crossings between a story mirror, its interiors and the trial rooms.

use open_shen_ecs::prelude::*;
use open_shen_player_quest::QuestScripts;
use open_shen_player_quest::state::{QuestBook, QuestState};
use open_shen_resources::{
    QuestContent, QuestContentType, ScenePoint, ScenePointKind, SubQuestRow,
};
use open_shen_types::{DungeonId, QuestId, SceneId};
use open_shen_world_dungeon::def::DungeonKind;
use open_shen_world_dungeon::{DungeonDef, EnterPlan};

use super::{Crossing, Door, place_in_dungeon};

pub(super) fn story_room(kind: &DungeonKind) -> bool {
    *kind == DungeonKind::Plot
        || matches!(kind, DungeonKind::Other(name) if name == "DUNGEON_BIGWORLD_MIRROR")
}

fn names_scene(goal: &QuestContent, scene: SceneId) -> bool {
    goal.kind.known() == Some(QuestContentType::PresentAtSpecificScene)
        && goal.params == [i64::from(scene.0), 0]
}

fn allows(panel: &ScenePoint, row: &SubQuestRow, dungeon: DungeonId, scene: SceneId) -> bool {
    if !panel.forbid_simple_unlock
        || panel.kind != ScenePointKind::DungeonEntry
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

#[cfg(test)]
mod tests {
    use open_shen_resources::{QuestContent, QuestContentType, ScenePointKind, TypeName};

    use super::*;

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
