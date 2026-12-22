//! Plot contents: the only ones the client may move.

use open_shen_resources::{QuestContent, QuestContentType};

use super::{ContentCx, ContentEvent, Step, first_is};
use crate::api::state;
use crate::state::QuestState;
use crate::tables;

fn plot(kind: QuestContentType, content: &QuestContent, event: &ContentEvent) -> Option<Step> {
    let ContentEvent::Plot { kind: sent, param, add } = *event else {
        return None;
    };
    (sent == kind && first_is(content, param)).then_some(Step::Add(add))
}

pub(super) fn finish_plot(
    cx: &ContentCx,
    content: &QuestContent,
    event: &ContentEvent,
) -> Option<Step> {
    let step = plot(QuestContentType::FinishPlot, content, event)?;
    let data = tables(cx.world);
    let windows = data.quest().plot_windows(cx.quest);
    let active = |&id| state(cx.world, cx.player, id) == QuestState::Unfinished;

    (windows.is_empty() || windows.iter().any(active)).then_some(step)
}

pub(super) fn not_finish_plot(
    _: &ContentCx,
    content: &QuestContent,
    event: &ContentEvent,
) -> Option<Step> {
    plot(QuestContentType::NotFinishPlot, content, event)
}
