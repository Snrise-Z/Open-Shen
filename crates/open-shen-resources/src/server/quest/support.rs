use std::collections::{BTreeMap, BTreeSet};

use open_shen_types::{QuestId, TalkId};
use serde::Deserialize;

use crate::{
    LogicType, MainQuestType, PackError, QuestCond, QuestCondType, QuestContentType, QuestExec,
    QuestExecType, QuestShowType, QuestTables, SubQuestRow,
};

const UNFINISHED: i64 = 2;
const FAILED: i64 = 4;
const FINISHED: i64 = 3;
const PROLOGUE: QuestId = QuestId(35724);
const UNUSED_START: QuestId = QuestId(99901);
const UNUSED_END: QuestId = QuestId(99902);

pub(crate) const PATH: &str = "Server/QuestSupport.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Review {
    sub_id: QuestId,
    finish_id: QuestId,
    accept_after: QuestId,
    during_item: Option<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct Support {
    pub dormant: BTreeSet<QuestId>,
    pub companions: BTreeSet<QuestId>,
    pub transitions: BTreeSet<QuestId>,
    pub plot_windows: BTreeMap<QuestId, Vec<QuestId>>,
}

impl QuestExec {
    pub(super) fn sets_global(&self, key: u32, value: i32) -> bool {
        self.kind.known() == Some(QuestExecType::SetQuestGlobalVar)
            && matches!(self.params.as_slice(), [id, number]
                if id.parse::<u32>() == Ok(key) && number.parse::<i32>() == Ok(value))
    }
}

impl SubQuestRow {
    pub(super) fn ends_on_own_plot(&self) -> bool {
        let [goal] = self.finish_cond.as_slice() else {
            return false;
        };
        goal.kind.known() == Some(QuestContentType::FinishPlot)
            && goal.params == [i64::from(self.id.0), 0]
            && goal.param_str.is_empty()
            && goal.count == 0
            && matches!(self.finish_cond_comb, LogicType::None | LogicType::And)
    }

    /// The single flag this step is waiting for and the other quest raises.
    pub(super) fn global_handoff(&self, action: &QuestExec) -> Option<u32> {
        let [goal] = self.finish_cond.as_slice() else {
            return None;
        };
        let &[id, value] = goal.params.as_slice() else {
            return None;
        };
        let key = u32::try_from(id).ok()?;
        let value = i32::try_from(value).ok()?;

        (goal.kind.known() == Some(QuestContentType::QuestGlobalVarEqual)
            && matches!(self.finish_cond_comb, LogicType::None | LogicType::And)
            && goal.target() == 1
            && key != 0
            && value != 0
            && action.sets_global(key, value))
        .then_some(key)
    }
}

pub(crate) const CHOICES: &str = "Server/QuestPlotChoice.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlotChoice {
    sub_id: QuestId,
    windows: Vec<QuestId>,
}

impl PlotChoice {
    fn matches(&self, tables: &QuestTables) -> bool {
        let live = |id| {
            tables
                .subs
                .get(id)
                .filter(|step| step.accept.is_some() && !tables.is_inactive_step(id))
        };
        let Some(choice) = live(self.sub_id) else {
            return false;
        };
        let [write] = choice.finish_exec.as_slice() else {
            return false;
        };
        let Some(first) = self.windows.first().and_then(|&id| live(id)) else {
            return false;
        };

        let mut seen = BTreeSet::new();
        choice.show_type == QuestShowType::Hidden
            && choice.ends_on_own_plot()
            && choice.main != first.main
            && self.windows.iter().all(|&id| {
                seen.insert(id)
                    && live(id).is_some_and(|window| {
                        window.main == first.main && window.global_handoff(write).is_some()
                    })
            })
    }
}

impl QuestTables {
    /// The reply can only start during the plot, but only its hidden successor counts it.
    pub fn reply_plot(&self, id: TalkId) -> Option<QuestId> {
        let talk = self.talk.talks.get(id)?;
        let [guard] = talk.begin_cond.as_slice() else {
            return None;
        };
        if guard.kind.known() != Some(QuestCondType::StateEqual)
            || guard.number(1) != Some(UNFINISHED)
            || self.mains.get(talk.quest_id)?.kind != MainQuestType::Archon
        {
            return None;
        }

        let plot = self
            .subs
            .get(QuestId(u32::try_from(guard.number(0)?).ok()?))?;
        let [receiver] = self.content_candidates(QuestContentType::CompleteTalk, i64::from(id.0))
        else {
            return None;
        };
        let next = self.subs.get(*receiver)?;
        let [goal] = next.finish_cond.as_slice() else {
            return None;
        };

        (plot.main == talk.quest_id
            && plot.ends_on_own_plot()
            && !plot.finish_parent
            && next.main == plot.main
            && next.order == plot.order.checked_add(1)?
            && next.show_type == QuestShowType::Hidden
            && !next.is_rewind
            && next.fail_cond.is_empty()
            && next.accept.as_ref()?.conds.len() == 1
            && requires(next, plot.id, FINISHED)
            && goal.target() == 1)
            .then_some(plot.id)
    }

    /// The reply whose client guard would close if the plot finished first.
    pub fn plot_reply(&self, plot: QuestId) -> Option<TalkId> {
        let row = self.subs.get(plot)?;
        if !row.ends_on_own_plot() || !row.fail_cond.is_empty() {
            return None;
        }

        let mut replies = self.post_quests(plot).iter().filter_map(|&id| {
            let next = self.subs.get(id)?;
            let [goal] = next.finish_cond.as_slice() else {
                return None;
            };
            if goal.kind.known() != Some(QuestContentType::CompleteTalk) {
                return None;
            }

            let talk = TalkId(u32::try_from(*goal.params.first()?).ok()?);
            (self.reply_plot(talk) == Some(plot)).then_some(talk)
        });
        let first = replies.next()?;

        replies.next().is_none().then_some(first)
    }

    pub(crate) fn checked_plot_windows(
        &self,
        reviews: Vec<PlotChoice>,
    ) -> Result<BTreeMap<QuestId, Vec<QuestId>>, PackError> {
        let mut choices = BTreeMap::new();
        for (row, choice) in reviews.into_iter().enumerate() {
            if !choice.matches(self) {
                return Err(PackError::Invalid {
                    path: CHOICES.to_owned(),
                    row,
                    message: format!("quest {}: selection or flag window changed", choice.sub_id),
                });
            }
            if choices.insert(choice.sub_id, choice.windows).is_some() {
                return Err(PackError::DuplicateKey {
                    path: CHOICES.to_owned(),
                    row,
                    key: choice.sub_id.to_string(),
                });
            }
        }

        Ok(choices)
    }
}

pub(crate) const TRANSITIONS: &str = "Server/QuestTransition.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Transition {
    sub_id: QuestId,
    next_id: QuestId,
    accept_cond_comb: LogicType,
    accept_cond: Vec<QuestCond>,
}

pub(crate) fn transitions(
    tables: &QuestTables,
    reviews: Vec<Transition>,
) -> Result<BTreeSet<QuestId>, PackError> {
    let mut ids = BTreeSet::new();
    for (row, review) in reviews.into_iter().enumerate() {
        if !review.matches(tables) {
            return Err(PackError::Invalid {
                path: TRANSITIONS.to_owned(),
                row,
                message: format!("quest {}: entry guard or successor changed", review.sub_id),
            });
        }
        if !ids.insert(review.sub_id) {
            return Err(PackError::DuplicateKey {
                path: TRANSITIONS.to_owned(),
                row,
                key: review.sub_id.to_string(),
            });
        }
    }

    Ok(ids)
}

impl Transition {
    fn matches(&self, tables: &QuestTables) -> bool {
        let Some(step) = tables.subs.get(self.sub_id) else {
            return false;
        };
        let Some(next) = tables.subs.get(self.next_id) else {
            return false;
        };
        let Some(accept) = &step.accept else {
            return false;
        };

        !tables.is_inactive_step(step.id)
            && !tables.is_companion(step.id)
            && super::inactive_tail::no_effects(step)
            && step.finish_cond.is_empty()
            && accept.begin_exec.is_empty()
            && accept.conds == self.accept_cond
            && accept.cond_comb == self.accept_cond_comb
            && self.has_entry_guard()
            && next.main == step.main
            && next.order > step.order
            && !next.finish_cond.is_empty()
            && requires(next, step.id, FINISHED)
    }

    fn has_entry_guard(&self) -> bool {
        use QuestCondType::{ActivityCond, ActivityEnd, PlayerEnterRegion, StateEqual};

        let valid = |cond: &QuestCond, kind| {
            cond.kind.known() == Some(kind) && cond.params.first().is_some_and(|&id| id > 0)
        };
        match (self.accept_cond_comb, self.accept_cond.as_slice()) {
            (LogicType::Or, regions) if !regions.is_empty() => regions.iter().all(|cond| {
                valid(cond, PlayerEnterRegion) && cond.params.get(1).is_some_and(|&id| id > 0)
            }),
            (LogicType::AOrBOrEtcAnd, [a, b, ended, quests @ ..]) => {
                valid(a, ActivityCond)
                    && valid(b, ActivityCond)
                    && valid(ended, ActivityEnd)
                    && !quests.is_empty()
                    && quests.iter().all(|cond| {
                        valid(cond, StateEqual) && cond.params.get(1) == Some(&FINISHED)
                    })
            }
            _ => false,
        }
    }
}

pub(crate) fn validate(tables: &QuestTables, reviews: Vec<Review>) -> Result<Support, PackError> {
    let mut support = Support::default();
    for (row, review) in reviews.into_iter().enumerate() {
        if let Err(reason) = review.check(tables) {
            return Err(PackError::Invalid {
                path: PATH.to_owned(),
                row,
                message: format!("quest {}: {reason}", review.sub_id),
            });
        }
        let ids = if review.accept_after == UNUSED_END {
            &mut support.dormant
        } else {
            &mut support.companions
        };
        if !ids.insert(review.sub_id) {
            return Err(PackError::DuplicateKey {
                path: PATH.to_owned(),
                row,
                key: review.sub_id.to_string(),
            });
        }
    }
    Ok(support)
}

impl Review {
    fn check(&self, tables: &QuestTables) -> Result<(), &'static str> {
        let step = tables.subs.get(self.sub_id).ok_or("missing step")?;
        let end = tables.subs.get(self.finish_id).ok_or("missing terminal")?;
        let prior = tables
            .subs
            .get(self.accept_after)
            .ok_or("missing trigger")?;
        if end.main != step.main || !end.finish_parent || end.finish_cond.is_empty() {
            return Err("expected a real terminal in the same parent");
        }
        if !step.finish_cond.is_empty()
            || !step.fail_cond.is_empty()
            || !step.gain_items.is_empty()
            || tables.is_inactive_tail(step.id)
            || tables.coop.point_of_accept_quest(step.id).is_some()
            || tables.coop.point_of_end_quest(step.id).is_some()
            || (tables.coop.quest_points.contains_key(&step.id)
                && (prior.id != UNUSED_END || step.is_rewind || step.finish_parent))
        {
            return Err("expected an unclaimed step without objectives or rewards");
        }
        if let Some(item) = self.during_item {
            if prior.id == UNUSED_END
                || item == 0
                || !item_guard(step, item)
                || !requires(step, prior.id, UNFINISHED)
            {
                return Err("live reminder lost its item or active step");
            }
            for &next in tables.post_quests(step.id) {
                let reader = tables.subs.get(next).ok_or("missing reminder reader")?;
                if reader.main != step.main
                    || reader.order <= step.order
                    || !requires(reader, step.id, UNFINISHED)
                    || !requires(reader, prior.id, FINISHED)
                    || !item_guard(reader, item)
                {
                    return Err("a step outside the reminder pair reads this step");
                }
            }
        } else if !requires(step, prior.id, FINISHED)
            || (prior.id != UNUSED_END && !tables.post_quests(step.id).is_empty())
        {
            return Err("the reviewed prerequisite or its readers changed");
        }
        if prior.id == UNUSED_END {
            return check_unused_route(tables, prior);
        }
        if prior.main != step.main
            || prior.finish_parent
            || prior.finish_cond.is_empty()
            || prior.order >= step.order
            || step.finish_parent
            || step.fail_parent
            || step.show_type != QuestShowType::Hidden
            || step.is_mp_block
            || step.ban_type.is_some()
            || !step.finish_exec.is_empty()
            || !step.fail_exec.is_empty()
            || !step.exclusive_npc_list.is_empty()
            || !step.shared_npc_list.is_empty()
            || !step.exclusive_place_list.is_empty()
            || !tables
                .content_candidates(QuestContentType::QuestStateEqual, i64::from(step.id.0))
                .is_empty()
        {
            return Err("expected an independent hidden companion");
        }
        let accept = step.accept.as_ref().ok_or("missing accept row")?;
        if accept.begin_exec.iter().any(|exec| {
            !matches!(
                exec.kind.known(),
                Some(QuestExecType::NotifyGroupLua | QuestExecType::RegisterDynamicGroup)
            )
        }) {
            return Err("unexpected companion action");
        }
        Ok(())
    }
}

fn item_guard(step: &SubQuestRow, item: u32) -> bool {
    let Some(accept) = &step.accept else {
        return false;
    };
    matches!(accept.cond_comb, LogicType::None | LogicType::And)
        && accept.begin_exec.is_empty()
        && accept.conds.iter().any(|cond| {
            cond.kind.known() == Some(QuestCondType::PackHaveItem)
                && cond.params.starts_with(&[i64::from(item), 1])
        })
}

fn requires(step: &SubQuestRow, prior: QuestId, state: i64) -> bool {
    let Some(accept) = &step.accept else {
        return false;
    };
    let absent = accept
        .conds
        .iter()
        .map(|c| {
            c.kind.known() != Some(QuestCondType::StateEqual)
                || !c.params.starts_with(&[i64::from(prior.0), state])
        })
        .collect::<Vec<_>>();
    accept.cond_comb != LogicType::Not && !accept.cond_comb.eval(&absent)
}

fn check_unused_route(tables: &QuestTables, last: &SubQuestRow) -> Result<(), &'static str> {
    let first = tables
        .subs
        .get(UNUSED_START)
        .ok_or("missing unused entrance")?;
    let prologue = tables.subs.get(PROLOGUE).ok_or("missing prologue step")?;
    if requires(last, first.id, FINISHED)
        && requires(first, prologue.id, FAILED)
        && prologue.finish_parent
        && prologue.fail_cond.is_empty()
    {
        return Ok(());
    }
    Err("the disabled route may now be reachable")
}
