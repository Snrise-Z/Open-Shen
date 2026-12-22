use open_shen_ecs::prelude::*;
use open_shen_proto::game::ActionReasonType;
use open_shen_resources::{
    ActivityTables, ResourcePack, ScenePointKind, TransPointType, VeteranStart, WorldAreaType,
};
use tracing::warn;

use crate::basic::open_state::{self, OpenStateId, OpenStates};
use crate::basic::props::{PlayerProp, PropNotify, write_prop};
use crate::item::{self, ActionReason, ItemClass, ItemHistory};
use crate::scene_progress::{MapAreas, SceneProgress};

pub(crate) fn on_login(world: &mut World, player: Entity) {
    let data = world.resource::<GameData>().0.clone();
    if let Some(start) = data.veteran_start() {
        apply(world, player, start);
    }
}

fn apply(world: &mut World, player: Entity, start: &VeteranStart) {
    let data = world.resource::<GameData>().0.clone();
    let current = world.get::<OpenStates>(player);
    let missing: Vec<_> = start
        .open_states
        .iter()
        .copied()
        .map(OpenStateId)
        .filter(|&id| !current.is_some_and(|states| states.is_open(id)))
        .map(|id| (id, 1))
        .collect();
    if !missing.is_empty() {
        open_state::set_on_login(world, player, missing);
    }

    write_prop(world, player, PlayerProp::IsFlyable, 1, PropNotify::Silent);
    write_prop(world, player, PlayerProp::IsDiveable, 1, PropNotify::Silent);
    chart_worlds(world, player, &data, start);
    give_tools(world, player, &data, start);
}

// The login snapshot carries the map. Discovery events would count as player actions.
fn chart_worlds(world: &mut World, player: Entity, data: &ResourcePack, start: &VeteranStart) {
    let scenes = data.scene();
    let expiring = data
        .try_activity()
        .map(ActivityTables::expiring_points)
        .unwrap_or_default();
    let mut entity = world.entity_mut(player);
    let mut progress = entity.entry::<SceneProgress>().or_default().into_mut();
    for &scene in &start.world_scenes {
        let points = progress.0.entry(scene).or_default();
        points.unlocked = true;
        let Some(file) = scenes.points.get(&scene) else {
            continue;
        };
        for (&id, point) in &file.points {
            if point.kind != ScenePointKind::SceneTransPoint
                || !matches!(
                    point.trans_type,
                    TransPointType::Normal | TransPointType::Tower
                )
                || expiring.contains_key(&(scene, id))
                || points.locked_points.contains(&id)
                || points.not_explored.contains(&id)
            {
                continue;
            }

            if point.group_limit {
                points.group_unlimit.insert(id);
            }
            if !point.unlocked {
                points.points.insert(id);
            }
        }
    }

    for area in scenes.world_areas.iter() {
        if area.area_type == WorldAreaType::Level1
            && let Some(points) = progress.0.get_mut(&area.scene_id)
            && start.world_scenes.contains(&area.scene_id)
        {
            points.areas.insert(area.area_id1);
        }
    }

    let mut fog = entity.entry::<MapAreas>().or_default().into_mut();
    for area in scenes.map_areas.iter() {
        if start.world_scenes.contains(&area.scene_id) {
            fog.0.entry(area.id).or_insert(true);
        }
    }
}

fn give_tools(world: &mut World, player: Entity, data: &ResourcePack, start: &VeteranStart) {
    for &tool in &start.tools {
        let history = world.get::<ItemHistory>(player);
        if history.is_some_and(|items| items.contains(tool.item))
            || item::count(world, player, tool.item) != 0
            || item::classify(data, tool.item) != Some(ItemClass::Material)
            || item::room_for(world, player, tool.item) < tool.count
        {
            continue;
        }

        let reason = ActionReason::new(ActionReasonType::NONE);
        let result = item::grant(world, player, &[tool], reason);
        if result.obtained.is_empty() {
            warn!(item = tool.item.0, "could not add a veteran starter tool");
        }
    }
}

#[cfg(test)]
mod tests {
    use open_shen_types::ItemCount;

    use super::*;
    use crate::basic::open_state::{self, OpenStateId, OpenStates};
    use crate::basic::props::{PlayerProp, prop};
    use crate::basic::testing::{Harness, NOW, ORE};
    use crate::event::PlayerEventKind;
    use crate::item::count;
    use crate::scene_progress::tests::{DOMAIN, OTHER_WORLD, PLOT_DOOR, STATUE, TEYVAT, WAYPOINT};
    use crate::scene_progress::{is_area_unlocked, is_point_unlocked, scene_points};

    fn profile() -> VeteranStart {
        VeteranStart {
            open_states: [1, 31].into(),
            world_scenes: [TEYVAT, OTHER_WORLD].into(),
            tools: vec![ItemCount { item: ORE, count: 2 }],
            home_module: None,
            open_commission_cities: false,
        }
    }

    #[test]
    fn charting_worlds_opens_their_statues_and_areas_without_synthetic_discoveries() {
        let mut h = Harness::spawned();
        apply(&mut h.world, h.player, &profile());
        h.settle();

        for point in [WAYPOINT, STATUE] {
            assert!(is_point_unlocked(&h.world, h.player, TEYVAT, point));
        }
        for door in [DOMAIN, PLOT_DOOR] {
            assert!(!is_point_unlocked(&h.world, h.player, TEYVAT, door));
        }

        assert!(is_area_unlocked(&h.world, h.player, TEYVAT, 1));
        assert!(is_area_unlocked(&h.world, h.player, OTHER_WORLD, 20));
        assert!(
            scene_points(&h.world, h.player, OTHER_WORLD)
                .unwrap()
                .unlocked
        );
        assert!(!h.events().iter().any(|event| matches!(
            event,
            PlayerEventKind::PointUnlocked { .. } | PlayerEventKind::AreaUnlocked { .. }
        )));
    }

    #[test]
    fn returning_players_keep_nonbinary_states_and_receive_tools_only_once() {
        let mut h = Harness::spawned();
        open_state::set_on_login(&mut h.world, h.player, [(OpenStateId(1), 2)]);
        apply(&mut h.world, h.player, &profile());
        h.settle();
        let mut restored = Harness::restored(&h.snapshot(), NOW, false);
        let player = restored.player;
        apply(&mut restored.world, player, &profile());
        restored.settle();

        let states = restored.world.get::<OpenStates>(player).unwrap();
        assert_eq!(states.get(OpenStateId(1)), 2);
        assert_eq!(states.get(OpenStateId(31)), 1);
        assert_eq!(prop(&restored.world, player, PlayerProp::IsFlyable), 1);
        assert_eq!(count(&restored.world, player, ORE), 2);
    }
}
