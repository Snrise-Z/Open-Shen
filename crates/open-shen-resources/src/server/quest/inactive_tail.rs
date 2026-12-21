use std::collections::BTreeSet;

use open_shen_types::QuestId;
use serde::Deserialize;

use crate::{PackError, QuestCondType, QuestContentType, QuestTables, SubQuestRow};

const STATE_FINISHED: i64 = 3;

pub(crate) const PATH: &str = "Server/QuestInactiveTail.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InactiveTail {
    sub_id: QuestId,
    finish_id: QuestId,
    accept_after: QuestId,
}

pub(crate) fn validate(
    tables: &QuestTables,
    rows: Vec<InactiveTail>,
) -> Result<BTreeSet<QuestId>, PackError> {
    let mut tails = BTreeSet::new();
    for (row, review) in rows.into_iter().enumerate() {
        if !tails.insert(review.sub_id) {
            return Err(PackError::DuplicateKey {
                path: PATH.to_owned(),
                row,
                key: review.sub_id.to_string(),
            });
        }

        if let Err(reason) = review.check(tables) {
            return Err(PackError::Invalid {
                path: PATH.to_owned(),
                row,
                message: format!("quest {}: {reason}", review.sub_id),
            });
        }
    }

    Ok(tails)
}

impl InactiveTail {
    fn check(&self, tables: &QuestTables) -> Result<(), &'static str> {
        let step = tables.subs.get(self.sub_id).ok_or("missing step")?;
        let end = tables.subs.get(self.finish_id).ok_or("missing terminal")?;
        let main = tables.mains.get(step.main).ok_or("missing parent")?;
        if main.repeatable
            || step.main != end.main
            || !end.finish_parent
            || end.finish_cond.is_empty()
        {
            return Err("expected a terminal of the same non-repeating parent");
        }

        let steps = tables
            .subs_of(step.main)
            .iter()
            .filter_map(|&q| tables.subs.get(q));
        if steps
            .filter(|s| s.finish_parent)
            .any(|s| s.order >= step.order)
        {
            return Err("not after every terminal");
        }
        if !tables.subs.contains(self.accept_after) || !self.matches_trigger(step) {
            return Err("accept trigger changed");
        }
        if !empty_step(step) {
            return Err("step has objectives, effects, rewards or occupancy");
        }
        if referenced(tables, step.id) {
            return Err("a quest, chapter or talk depends on this step");
        }

        Ok(())
    }

    fn matches_trigger(&self, step: &SubQuestRow) -> bool {
        let Some(accept) = &step.accept else {
            return false;
        };
        let [cond] = accept.conds.as_slice() else {
            return false;
        };
        accept.begin_exec.is_empty()
            && cond.kind.known() == Some(QuestCondType::StateEqual)
            && cond
                .params
                .starts_with(&[i64::from(self.accept_after.0), STATE_FINISHED])
    }
}

fn empty_step(step: &SubQuestRow) -> bool {
    step.finish_cond.is_empty()
        && step.fail_cond.is_empty()
        && !step.finish_parent
        && !step.fail_parent
        && step.finish_exec.is_empty()
        && step.fail_exec.is_empty()
        && step.gain_items.is_empty()
        && step.exclusive_npc_list.is_empty()
        && step.shared_npc_list.is_empty()
        && step.exclusive_place_list.is_empty()
        && step.sub_id_set == 0
        && !step.is_mp_block
        && step.ban_type.is_none()
}

fn referenced(tables: &QuestTables, id: QuestId) -> bool {
    let key = i64::from(id.0);
    let content = [
        QuestContentType::QuestStateEqual,
        QuestContentType::QuestStateNotEqual,
    ];
    if !tables.post_quests(id).is_empty()
        || content
            .iter()
            .any(|&kind| !tables.content_candidates(kind, key).is_empty())
        || tables
            .chapters
            .iter()
            .any(|c| c.begin_quest_id == id || c.end_quest_id == id)
        || tables
            .personal_lines
            .iter()
            .any(|l| l.start_quest_id == id || l.pre_quest_id.contains(&id))
        || tables.coop.quest_points.contains_key(&id)
        || tables.quick_launches.contains(id)
    {
        return true;
    }

    // The post-quest index covers only the first bound of an interval.
    let intervals = tables.accept_candidates_of(QuestCondType::StateInterval);
    for step in intervals.iter().filter_map(|&q| tables.subs.get(q)) {
        if step.accept.iter().flat_map(|a| &a.conds).any(|c| {
            c.kind.known() == Some(QuestCondType::StateInterval) && c.params.get(1) == Some(&key)
        }) {
            return true;
        }
    }

    tables
        .talk
        .talks
        .iter()
        .flat_map(|t| &t.begin_cond)
        .any(|c| match c.kind.known() {
            Some(QuestCondType::StateInterval) => {
                c.number(0) == Some(key) || c.number(1) == Some(key)
            }
            Some(
                QuestCondType::StateEqual
                | QuestCondType::StateNotEqual
                | QuestCondType::QuestStateNotEqual,
            ) => c.number(0) == Some(key),
            _ => false,
        })
}
