use std::collections::BTreeSet;

use open_shen_types::QuestId;
use serde::Deserialize;

use crate::{
    LogicType, PackError, QuestCondType, QuestContentType, QuestExecType, QuestShowType,
    QuestTables, SubQuestRow,
};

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
}

#[derive(Debug, Default)]
pub(crate) struct Support {
    pub dormant: BTreeSet<QuestId>,
    pub companions: BTreeSet<QuestId>,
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
            || tables.coop.quest_points.contains_key(&step.id)
        {
            return Err("expected an unclaimed step without objectives or rewards");
        }
        if !requires(step, prior.id, FINISHED) {
            return Err("the reviewed prerequisite is no longer required");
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
            || !tables.post_quests(step.id).is_empty()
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
