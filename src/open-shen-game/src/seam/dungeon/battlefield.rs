//! One-way crossings between the solo stages of a beast tide.

use open_shen_ecs::prelude::*;
use open_shen_player_quest::state::{QuestBook, QuestState};
use open_shen_resources::{LogicType, QuestContentType, SubQuestRow};
use open_shen_types::{DungeonId, SceneId};
use open_shen_world_dungeon::DungeonDef;
use open_shen_world_dungeon::def::{DungeonKind, Involve};

use super::Door;

pub(super) const BEAST_TIDE: &str = "DUNGEON_BEAST_TIDE";

#[derive(Debug, PartialEq, Eq)]
struct Route {
    dungeon: DungeonId,
    destination: SceneId,
    entrance: Door,
    shortcut: Option<Door>,
}

impl Door {
    fn leads_to(self, data: &GameData, dungeon: DungeonId) -> bool {
        data.0
            .scene()
            .points
            .get(&self.scene)
            .and_then(|points| points.get(self.point))
            .is_some_and(|point| point.forbid_simple_unlock && point.is_single_entry_for(dungeon))
    }
}

fn battlefield(def: &DungeonDef) -> bool {
    def.involve == Involve::OnlySingle
        && matches!(&def.kind, DungeonKind::Other(kind) if kind == BEAST_TIDE)
}

impl Route {
    fn read(row: &SubQuestRow) -> Option<Self> {
        let [enter, at] = &row.finish_cond[..] else {
            return None;
        };
        if !row.is_rewind
            || row.finish_cond_comb != LogicType::Or
            || enter.kind.known() != Some(QuestContentType::EnterDungeon)
            || at.kind.known() != Some(QuestContentType::PresentAtSpecificScene)
        {
            return None;
        }

        let ([id, panel], [scene, 0]) = (&enter.params[..], &at.params[..]) else {
            return None;
        };
        let begin = &row.accept.as_ref()?.begin_exec;
        let entrance = Door::paired(begin.first()?, row.finish_exec.first()?)?;
        if enter.param_str.parse::<u32>() != Ok(entrance.scene.0)
            || *panel != i64::from(entrance.point.0)
        {
            return None;
        }

        let shortcut = match (&begin[1..], &row.finish_exec[1..]) {
            ([], []) => None,
            ([open], [close]) => Some(Door::paired(open, close)?),
            _ => return None,
        };

        Some(Self {
            dungeon: DungeonId(u32::try_from(*id).ok()?),
            destination: SceneId(u32::try_from(*scene).ok()?),
            entrance,
            shortcut,
        })
    }

    fn valid(&self, data: &GameData) -> bool {
        DungeonDef::resolve(data, self.dungeon)
            .is_ok_and(|def| battlefield(&def) && def.scene_id == self.destination)
            && self.entrance.leads_to(data, self.dungeon)
            && self.shortcut.is_none_or(|door| {
                door.scene != self.destination
                    && door.scene != self.entrance.scene
                    && door.leads_to(data, self.dungeon)
            })
    }
}

fn active(world: &World, player: Entity) -> Option<Route> {
    let book = world.get::<QuestBook>(player)?;
    let data = world.resource::<GameData>();
    data.0.try_dungeon()?;
    let mut routes = book.quests().filter_map(|quest| {
        if quest.state != QuestState::Unfinished {
            return None;
        }
        let route = Route::read(data.0.quest().subs.get(quest.id)?)?;

        route.valid(data).then_some(route)
    });
    let route = routes.next()?;

    routes.next().is_none().then_some(route)
}

pub(super) fn admits(world: &World, player: Entity, door: Door, dungeon: DungeonId) -> bool {
    let Some(route) = active(world, player) else {
        return false;
    };
    if route.dungeon != dungeon || !super::is_point_unlocked(world, player, door.scene, door.point)
    {
        return false;
    }

    route.entrance == door || route.shortcut == Some(door)
}

pub(super) fn between(from: &DungeonDef, to: &DungeonDef) -> bool {
    battlefield(from) && battlefield(to)
}

#[cfg(test)]
mod tests {
    use open_shen_resources::{
        AcceptData, OverlaySource, QuestContent, QuestExec, QuestExecType, TypeName,
    };
    use open_shen_types::PointId;

    use super::*;

    fn point(kind: QuestExecType, scene: &str, point: &str) -> QuestExec {
        QuestExec {
            kind: TypeName::Known(kind),
            params: vec![scene.into(), point.into()],
        }
    }

    fn crossing() -> SubQuestRow {
        use QuestExecType::{LockPoint, UnlockPoint};

        SubQuestRow {
            is_rewind: true,
            accept: Some(AcceptData {
                cond_comb: LogicType::None,
                conds: vec![],
                begin_exec: vec![point(UnlockPoint, "3", "51"), point(UnlockPoint, "17", "2")],
                source: OverlaySource::Inferred,
            }),
            finish_cond_comb: LogicType::Or,
            finish_cond: vec![
                QuestContent {
                    kind: TypeName::Known(QuestContentType::EnterDungeon),
                    param_str: "3".into(),
                    params: vec![42, 51],
                    ..Default::default()
                },
                QuestContent {
                    kind: TypeName::Known(QuestContentType::PresentAtSpecificScene),
                    params: vec![19, 0],
                    ..Default::default()
                },
            ],
            finish_exec: vec![point(LockPoint, "3", "51"), point(LockPoint, "17", "2")],
            ..Default::default()
        }
    }

    #[test]
    fn a_shortcut_needs_both_goals_and_matching_door_lifetimes() {
        let mut row = crossing();
        let route = Route::read(&row).unwrap();
        assert_eq!(route.dungeon, DungeonId(42));
        assert_eq!(route.destination, SceneId(19));
        assert_eq!(route.entrance.point, PointId(51));
        assert_eq!(
            route.shortcut,
            Some(Door { scene: SceneId(17), point: PointId(2) })
        );

        row.finish_cond_comb = LogicType::And;
        assert!(Route::read(&row).is_none());
        row.finish_cond_comb = LogicType::Or;
        row.finish_cond[0].params[1] = 52;
        assert!(Route::read(&row).is_none());
        row.finish_cond[0].params[1] = 51;
        row.finish_exec[1].params[1] = "1".into();
        assert!(Route::read(&row).is_none());
    }

    #[test]
    fn a_world_entrance_alone_does_not_open_a_shortcut() {
        let mut row = crossing();
        row.accept.as_mut().unwrap().begin_exec.pop();
        row.finish_exec.pop();
        assert_eq!(Route::read(&row).unwrap().shortcut, None);

        row.finish_cond.pop();
        assert!(Route::read(&row).is_none());
    }
}
