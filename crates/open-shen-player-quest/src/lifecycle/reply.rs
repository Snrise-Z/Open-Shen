//! Preserve a single verified half of a plot and its guarded reply across login.

use open_shen_ecs::prelude::*;
use open_shen_resources::{QuestContentType, QuestTables};
use open_shen_types::{QuestId, TalkId};

use super::accept_again;
use crate::ops::{QuestOp, RemoveKind, Tell, push};
use crate::state::{QuestBook, QuestState, SubQuest};

pub(super) fn waiting(quests: &QuestTables, live: &SubQuest) -> bool {
    quests
        .plot_reply(live.id)
        .is_some_and(|talk| live.early_talk != Some(talk))
}

pub(super) enum Pending {
    Talk(TalkId),
    Plot,
}

impl Pending {
    pub(super) fn at(quests: &QuestTables, book: &QuestBook, plot: QuestId) -> Option<Self> {
        let live = book.quest(plot)?;
        if live.state != QuestState::Unfinished {
            return None;
        }

        let expected = quests.plot_reply(plot)?;
        match (live.early_talk, live.finish_progress.as_slice()) {
            (Some(talk), [0]) if talk == expected => Some(Self::Talk(talk)),
            (None, [seen]) if *seen > 0 => Some(Self::Plot),
            _ => None,
        }
    }

    pub(super) fn restore(self, world: &mut World, player: Entity, plot: QuestId) {
        let Some(mut book) = world.get_mut::<QuestBook>(player) else {
            return;
        };
        let Some(live) = book.quests.get_mut(&plot) else {
            return;
        };
        if live.state != QuestState::Unfinished || live.early_talk.is_some() {
            return;
        }

        match self {
            Self::Talk(talk) => live.early_talk = Some(talk),
            Self::Plot => live.finish_progress.fill(1),
        }
    }
}

pub(super) enum Window {
    Keep,
    Reopen { plot: QuestId, receiver: QuestId },
}

impl Window {
    pub(super) fn at(quests: &QuestTables, book: &QuestBook, checkpoint: QuestId) -> Option<Self> {
        let before = book.quest(checkpoint)?;
        if before.state != QuestState::Finished {
            return None;
        }

        if let Some(window) = Self::closed(quests, book, before) {
            return Some(window);
        }

        // Replaying the preceding repair would spend its parts again, even before the first input.
        quests.post_quests(checkpoint).iter().find_map(|&id| {
            let plot = book.quest(id)?;
            if plot.main != before.main || quests.subs.get(id)?.is_rewind {
                return None;
            }

            match plot.state {
                QuestState::Unfinished if quests.plot_reply(id).is_some() => Some(Self::Keep),
                QuestState::Finished => Self::closed(quests, book, plot),
                _ => None,
            }
        })
    }

    fn closed(quests: &QuestTables, book: &QuestBook, plot: &SubQuest) -> Option<Self> {
        let talk = quests.plot_reply(plot.id)?;
        let [receiver] =
            quests.content_candidates(QuestContentType::CompleteTalk, i64::from(talk.0))
        else {
            return None;
        };
        let next = book.quest(*receiver)?;

        (plot.early_talk.is_none()
            && plot.finish_progress == [1]
            && next.state == QuestState::Unfinished
            && next.finish_progress == [0])
        .then_some(Self::Reopen { plot: plot.id, receiver: *receiver })
    }

    pub(super) fn resume(self, world: &mut World, player: Entity) {
        let Self::Reopen { plot, receiver } = self else {
            return;
        };
        let remove = QuestOp::Remove {
            quest: receiver,
            tell: Tell::Client,
            kind: RemoveKind::Rollback,
        };
        push(world, player, remove);
        accept_again(world, player, plot);
        Pending::Plot.restore(world, player, plot);
    }
}
