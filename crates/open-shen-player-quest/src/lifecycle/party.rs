//! Resume the outdoor party for a save that paid the parent at the mirror exit.

use open_shen_ecs::prelude::*;
use open_shen_player_core::team::facts::WorldFacts;
use open_shen_resources::{QuestContentType, QuestTables, SubQuestRow};
use open_shen_types::{MainQuestId, QuestId, SceneId};

use super::{insert_unstarted, now_secs};
use crate::error::QuestError;
use crate::gate::Startabilities;
use crate::state::{ParentQuest, ParentQuestState, QuestBook, QuestState};
use crate::tables;

const SPRINGS: MainQuestId = MainQuestId(5002);
const LAST_VISIT: QuestId = QuestId(500216);
const PARTY: QuestId = QuestId(500218);
const EXIT: QuestId = QuestId(500220);
const MIRROR: SceneId = SceneId(20227);
const NEXT: QuestId = QuestId(500301);

fn party_step(data: &QuestTables) -> Option<&SubQuestRow> {
    let main = data.mains.get(SPRINGS)?;
    let party = data.subs.get(PARTY)?;
    let exit = data.subs.get(EXIT)?;
    let [talk] = party.finish_cond.as_slice() else {
        return None;
    };
    let [leave] = exit.finish_cond.as_slice() else {
        return None;
    };

    (!main.repeatable
        && party.main == SPRINGS
        && exit.main == SPRINGS
        && party.finish_parent
        && !exit.finish_parent
        && talk.kind.known() == Some(QuestContentType::CompleteTalk)
        && talk.params.first() == Some(&i64::from(PARTY.0))
        && leave.kind.known() == Some(QuestContentType::LeaveScene)
        && leave.params.first() == Some(&i64::from(MIRROR.0))
        && data.post_quests(LAST_VISIT).contains(&EXIT)
        && data.post_quests(PARTY).contains(&NEXT))
    .then_some(party)
}

pub(super) fn paid_early(parent: &ParentQuest) -> bool {
    let done = |id| parent.children.get(&id) == Some(&QuestState::Finished);
    parent.id == SPRINGS
        && parent.total_finish_count == 1
        && done(LAST_VISIT)
        && done(EXIT)
        && !done(PARTY)
}

pub(super) fn resume(world: &mut World, player: Entity) -> Result<(), QuestError> {
    let Some(book) = world.get::<QuestBook>(player) else {
        return Ok(());
    };
    let Some(parent) = book.parent(SPRINGS).filter(|parent| paid_early(parent)) else {
        return Ok(());
    };
    if !matches!(
        parent.state,
        ParentQuestState::None | ParentQuestState::Finished
    ) || book.quests().any(|quest| quest.main == SPRINGS)
        || WorldFacts::of(world, player).in_mp()
        || !Startabilities::of(world).is_startable(SPRINGS)
    {
        return Ok(());
    }

    let data = tables(world);
    let Some(row) = party_step(data.quest()) else {
        return Ok(());
    };

    // Reaccepting the whole main would discard the recorded children and repeat the mirror.
    insert_unstarted(world, player, row, now_secs(world))?;
    let mut book = world
        .get_mut::<QuestBook>(player)
        .ok_or(QuestError::NotLive(PARTY))?;
    let parent = book
        .parents
        .get_mut(&SPRINGS)
        .ok_or(QuestError::ParentNotLive(SPRINGS))?;
    parent.state = ParentQuestState::None;

    Ok(())
}
