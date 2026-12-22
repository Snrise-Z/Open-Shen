use std::collections::{BTreeMap, BTreeSet};

use open_shen_types::{QuestId, TalkId};
use serde::Deserialize;

use crate::{
    LogicType, PackError, QuestCondType, QuestContent, QuestContentType, QuestTables, SubQuestRow,
    TalkRow,
};

const STATE_UNFINISHED: i64 = 2;
const STATE_FINISHED: i64 = 3;

pub(crate) const PATH: &str = "Server/QuestInactiveTail.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InactiveTail {
    sub_id: QuestId,
    finish_id: QuestId,
    accept_after: Option<QuestId>,
    inactive_talk: Option<TalkId>,
    discarded_desc_hash: Option<u32>,
    archived: Option<ArchivedStep>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArchivedStep {
    desc_hash: u32,
    finish: Vec<QuestContent>,
    fail: Vec<QuestContent>,
    mp_block: bool,
}

impl ArchivedStep {
    fn matches(&self, step: &SubQuestRow) -> bool {
        self.desc_hash != 0
            && self.desc_hash == step.desc_text_map_hash
            && self.finish == step.finish_cond
            && self.fail == step.fail_cond
            && self.mp_block == step.is_mp_block
            && no_writes(step)
    }
}

pub(crate) fn validate(
    tables: &QuestTables,
    rows: Vec<InactiveTail>,
) -> Result<BTreeSet<QuestId>, PackError> {
    let mut tails = BTreeMap::new();
    for (row, review) in rows.iter().enumerate() {
        if tails.insert(review.sub_id, review).is_some() {
            return Err(PackError::DuplicateKey {
                path: PATH.to_owned(),
                row,
                key: review.sub_id.to_string(),
            });
        }
    }

    for (row, review) in rows.iter().enumerate() {
        if let Err(reason) = review.check(tables, &tails) {
            return Err(PackError::Invalid {
                path: PATH.to_owned(),
                row,
                message: format!("quest {}: {reason}", review.sub_id),
            });
        }
    }

    Ok(tails.into_keys().collect())
}

impl InactiveTail {
    fn check(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &Self>,
    ) -> Result<(), &'static str> {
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
        if referenced(tables, step.id, self.inactive_talk) {
            return Err("step has external readers");
        }

        if let Some(archived) = &self.archived {
            let prior = self.accept_after.ok_or("missing archive anchor")?;
            if self.discarded_desc_hash.is_some()
                || self.inactive_talk.is_some()
                || !archived.matches(step)
                || !Self::matches_trigger(step, prior)
                || !tables
                    .subs
                    .get(prior)
                    .is_some_and(|row| row.main == step.main)
            {
                return Err("archived objective or trigger changed");
            }
            return self.check_links(tables, tails, step, prior);
        }
        if !no_effects(step) {
            return Err("step has effects, rewards or occupancy");
        }

        match (self.accept_after, self.discarded_desc_hash) {
            (Some(prior), None) => {
                if !step.finish_cond.is_empty() || !Self::matches_trigger(step, prior) {
                    return Err("objective or accept trigger changed");
                }
                self.check_links(tables, tails, step, prior)?;
                if let Some(id) = self.inactive_talk {
                    let talk = tables.talk.talks.get(id).ok_or("missing leaf talk")?;
                    self.check_leaf(talk, tables, step)?;
                }
            }
            (None, Some(hash)) if self.inactive_talk.is_none() => {
                check_discarded(tables, step, hash)?;
            }
            _ => return Err("expected either a trigger or a discarded label"),
        }

        Ok(())
    }

    fn check_links(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &Self>,
        step: &SubQuestRow,
        prior: QuestId,
    ) -> Result<(), &'static str> {
        let previous = tables.subs.get(prior).ok_or("missing trigger")?;
        let readers = tables.post_quests(step.id);
        if readers.iter().any(|id| !tails.contains_key(id)) {
            return Err("an active step depends on this tail");
        }

        // Decreasing order on every predecessor edge proves that the chain reaches its terminal.
        if let Some(parent) = tails.get(&previous.id) {
            if previous.order >= step.order || parent.finish_id != self.finish_id {
                return Err("tail chain cycles or crosses terminals");
            }
        } else if previous.id != self.finish_id
            && (previous.main == step.main || !readers.is_empty() || self.inactive_talk.is_some())
        {
            return Err("tail chain must start at the parent terminal");
        }

        Ok(())
    }

    fn matches_trigger(step: &SubQuestRow, prior: QuestId) -> bool {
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
                .starts_with(&[i64::from(prior.0), STATE_FINISHED])
    }

    fn check_leaf(
        &self,
        talk: &TalkRow,
        tables: &QuestTables,
        step: &SubQuestRow,
    ) -> Result<(), &'static str> {
        let id = talk.id;
        let [guard] = talk.begin_cond.as_slice() else {
            return Err("leaf talk must require only this step");
        };
        let key = i64::from(id.0);
        if talk.quest_id != step.main
            || !matches!(talk.begin_cond_comb, LogicType::None | LogicType::And)
            || guard.kind.known() != Some(QuestCondType::StateEqual)
            || guard.number(0) != Some(i64::from(self.sub_id.0))
            || guard.number(1) != Some(STATE_UNFINISHED)
            || !talk.finish_exec.is_empty()
            || !talk.next_talks.is_empty()
            || !tables.talk.led_from(id).is_empty()
            || !tables
                .accept_candidates(QuestCondType::CompleteTalk, key)
                .is_empty()
            || !tables
                .content_candidates(QuestContentType::CompleteTalk, key)
                .is_empty()
        {
            return Err("talk is not an isolated reader of this inactive step");
        }

        // COMPLETE_ANY_TALK keeps the IDs in a string outside the numeric content index.
        for row in tables.subs.iter() {
            for goal in row.finish_cond.iter().chain(&row.fail_cond) {
                if goal.kind.known() == Some(QuestContentType::CompleteAnyTalk)
                    && goal
                        .param_str
                        .split(',')
                        .any(|s| s.trim().parse() == Ok(id.0))
                {
                    return Err("a multi-talk objective names the leaf");
                }
            }
        }

        Ok(())
    }
}

fn check_discarded(
    tables: &QuestTables,
    step: &SubQuestRow,
    hash: u32,
) -> Result<(), &'static str> {
    let [goal] = step.finish_cond.as_slice() else {
        return Err("expected one discarded objective");
    };
    if step.accept.is_some()
        || hash == 0
        || step.desc_text_map_hash != hash
        || !tables.post_quests(step.id).is_empty()
        || !matches!(
            goal.kind.known(),
            Some(QuestContentType::CompleteTalk | QuestContentType::FinishPlot)
        )
        || goal.params.first() != Some(&i64::from(step.id.0))
        || goal.params.iter().skip(1).any(|&p| p != 0)
        || !goal.param_str.is_empty()
        || goal.count > 1
    {
        return Err("discarded objective or label changed");
    }

    Ok(())
}

pub(super) fn no_effects(step: &SubQuestRow) -> bool {
    step.fail_cond.is_empty() && !step.is_mp_block && no_writes(step)
}

fn no_writes(step: &SubQuestRow) -> bool {
    !step.finish_parent
        && !step.fail_parent
        && step.finish_exec.is_empty()
        && step.fail_exec.is_empty()
        && step.gain_items.is_empty()
        && step.exclusive_npc_list.is_empty()
        && step.shared_npc_list.is_empty()
        && step.exclusive_place_list.is_empty()
        && step.sub_id_set == 0
        && step.ban_type.is_none()
}

fn referenced(tables: &QuestTables, id: QuestId, leaf: Option<TalkId>) -> bool {
    let key = i64::from(id.0);
    let content = [
        QuestContentType::QuestStateEqual,
        QuestContentType::QuestStateNotEqual,
    ];
    if content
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
        .filter(|talk| Some(talk.id) != leaf)
        .flat_map(|t| &t.begin_cond)
        .any(|c| match c.kind.known() {
            Some(QuestCondType::StateInterval) => {
                c.number(0) == Some(key) || c.number(1) == Some(key)
            }
            Some(
                QuestCondType::StateEqual
                | QuestCondType::StateNotEqual
                | QuestCondType::QuestStateNotEqual
                | QuestCondType::QuestServerCondValid,
            ) => c.number(0) == Some(key),
            _ => false,
        })
}
