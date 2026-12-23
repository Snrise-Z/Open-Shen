use std::collections::{BTreeMap, BTreeSet};

use open_shen_types::{QuestId, TalkId};
use serde::Deserialize;

use crate::{
    LogicType, PackError, QuestCondType, QuestContent, QuestContentType, QuestExec, QuestExecType,
    QuestShowType, QuestTables, SubQuestRow, TalkRow,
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
    detached: Option<DetachedStep>,
    unbound_plot: Option<UnboundPlot>,
    retired_branch: Option<RetiredBranch>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetiredBranch {
    reader_id: QuestId,
    order: u32,
    desc_hash: u32,
    goal: QuestContent,
    notify: Option<QuestExec>,
    exit: bool,
}

impl RetiredBranch {
    fn matches(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &InactiveTail>,
        step: &SubQuestRow,
        end: &SubQuestRow,
    ) -> bool {
        if step.order != self.order
            || self.desc_hash == 0
            || step.desc_text_map_hash != self.desc_hash
            || step.accept.is_some()
            || step.finish_parent != self.exit
            || step.finish_cond.as_slice() != std::slice::from_ref(&self.goal)
            || step.finish_exec.as_slice() != self.notify.as_slice()
            || !step.fail_cond.is_empty()
            || !step.fail_exec.is_empty()
            || step.is_mp_block
            || !step.has_no_rewards_or_occupancy()
            || !tables.post_quests(step.id).is_empty()
        {
            return false;
        }

        if let Some(action) = &self.notify
            && action.kind.known() != Some(QuestExecType::NotifyGroupLua)
        {
            return false;
        }

        // A duplicate talk can precede the live exit, but only that exit owns the reply.
        if step.order <= end.order
            && (step.order == end.order
                || self.exit
                || self.goal.kind.known() != Some(QuestContentType::CompleteTalk)
                || end.finish_cond_comb != LogicType::Or
                || !end.finish_cond.contains(&self.goal))
        {
            return false;
        }

        self.has_live_exit(tables, tails, end)
    }

    fn has_live_exit(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &InactiveTail>,
        end: &SubQuestRow,
    ) -> bool {
        let Some(reader) = tables.subs.get(self.reader_id) else {
            return false;
        };
        if reader.main == end.main
            || reader.accept.is_none()
            || end.accept.is_none()
            || tails.contains_key(&reader.id)
            || tails.contains_key(&end.id)
            || !end
                .finish_exec
                .iter()
                .any(|action| reader.global_handoff(action).is_some())
        {
            return false;
        }

        tables.subs_of(end.main).iter().all(|&id| {
            if let Some(review) = tails.get(&id) {
                return review.finish_id == end.id
                    && review
                        .retired_branch
                        .as_ref()
                        .is_some_and(|branch| branch.reader_id == reader.id);
            }
            id == end.id
                || tables.subs.get(id).is_some_and(|row| {
                    row.order < end.order && !row.finish_parent && row.accept.is_some()
                })
        })
    }
}

/// The terminal hands control back to another quest through a flag, not a state edge.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UnboundPlot {
    order: u32,
    reader_id: QuestId,
    terminal_actions: Vec<QuestExec>,
}

impl UnboundPlot {
    fn matches(&self, tables: &QuestTables, step: &SubQuestRow, end: &SubQuestRow) -> bool {
        let Some(reader) = tables.subs.get(self.reader_id) else {
            return false;
        };

        step.order == self.order
            && step.accept.is_none()
            && step.show_type == QuestShowType::Hidden
            && !step.is_rewind
            && step.desc_text_map_hash == 0
            && step.step_desc_text_map_hash == 0
            && no_effects(step)
            && step.ends_on_own_plot()
            && tables.post_quests(step.id).is_empty()
            && !referenced(tables, step.id, None)
            && end.accept.is_some()
            && end.finish_exec == self.terminal_actions
            && reader.main != step.main
            && reader.accept.is_some()
            && self.returns_control_to(reader)
            && tables.subs_of(step.main).iter().all(|&id| {
                id == step.id
                    || id == end.id
                    || tables.subs.get(id).is_some_and(|other| {
                        other.order < end.order && !other.finish_parent && other.accept.is_some()
                    })
            })
    }

    fn returns_control_to(&self, reader: &SubQuestRow) -> bool {
        let Some(action) = self.terminal_actions.last() else {
            return false;
        };
        let Some(key) = reader.global_handoff(action) else {
            return false;
        };

        reader
            .finish_exec
            .iter()
            .any(|exec| exec.sets_global(key, 0))
    }
}

/// A removed branch can still end in a dungeon exit after the live story has moved on.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DetachedStep {
    next_id: QuestId,
    order: u32,
    desc_hash: u32,
    finish: Vec<QuestContent>,
    fail: Vec<QuestContent>,
    rollback_to: Option<QuestId>,
    exit: bool,
    duplicate_talk: Option<DuplicateTalk>,
}

/// Both unused records name conversations that can only begin on earlier, live steps.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DuplicateTalk {
    live: QuestId,
    mate: QuestId,
    cleanup: Vec<QuestExec>,
}

impl DuplicateTalk {
    fn matches(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &InactiveTail>,
        step: &SubQuestRow,
        end: &SubQuestRow,
    ) -> bool {
        let Some(live) = tables.subs.get(self.live) else {
            return false;
        };
        let mate = tails
            .get(&self.mate)
            .filter(|row| row.finish_id == end.id)
            .and_then(|row| row.detached.as_ref());
        let Some(other) = mate.and_then(|entry| entry.duplicate_talk.as_ref()) else {
            return false;
        };
        if other.mate != step.id
            || self.mate == step.id
            || self.live == other.live
            || live.main != end.main
            || live.order >= end.order
            || live.accept.is_none()
            || tails.contains_key(&self.live)
            || live.finish_cond != step.finish_cond
            || !self.owns_talk(tables, live)
            || !step.finish_exec.is_empty()
            || step.finish_parent
            || !step.has_no_rewards_or_occupancy()
            || step.fail_exec != self.cleanup
            || !step
                .fail_cond
                .iter()
                .all(|goal| live.fail_cond.contains(goal))
        {
            return false;
        }

        let readers = tables.post_quests(step.id);
        if step.accept.is_none() {
            return readers == [self.mate] && !step.is_mp_block && self.cleanup.is_empty();
        }

        let [reset, unlock, remove] = self.cleanup.as_slice() else {
            return false;
        };
        readers.is_empty()
            && InactiveTail::matches_trigger(step, self.mate)
            && live.fail_exec == self.cleanup
            && live.is_mp_block == step.is_mp_block
            && rollback_target(reset)
                .and_then(|id| tables.subs.get(id))
                .is_some_and(|row| row.main == step.main && row.order < live.order)
            && unlock.kind.known() == Some(QuestExecType::UnlockAvatarTeamV2)
            && remove.kind.known() == Some(QuestExecType::RemoveTrialAvatar)
    }

    fn owns_talk(&self, tables: &QuestTables, live: &SubQuestRow) -> bool {
        let [goal] = live.finish_cond.as_slice() else {
            return false;
        };
        let Some(id) = goal.params.first().and_then(|&n| u32::try_from(n).ok()) else {
            return false;
        };
        let Some(talk) = tables.talk.talks.get(TalkId(id)) else {
            return false;
        };
        let [guard] = talk.begin_cond.as_slice() else {
            return false;
        };

        goal.kind.known() == Some(QuestContentType::CompleteTalk)
            && talk.quest_id == live.main
            && guard.kind.known() == Some(QuestCondType::StateEqual)
            && guard.number(0) == Some(i64::from(self.live.0))
            && guard.number(1) == Some(STATE_UNFINISHED)
    }
}

impl DetachedStep {
    fn matches(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &InactiveTail>,
        step: &SubQuestRow,
        end: &SubQuestRow,
    ) -> bool {
        if step.order != self.order
            || self.desc_hash == 0
            || step.desc_text_map_hash != self.desc_hash
            || step.finish_cond.is_empty()
            || step.finish_cond != self.finish
            || step.fail_cond != self.fail
            || step.finish_parent != self.exit
        {
            return false;
        }

        if let Some(pair) = &self.duplicate_talk {
            return self.rollback_to.is_none() && pair.matches(tables, tails, step, end);
        }
        if step.accept.is_some()
            || !tables.post_quests(step.id).is_empty()
            || step.is_mp_block
            || !step.fail_exec.is_empty()
            || !step.has_no_rewards_or_occupancy()
        {
            return false;
        }

        if self.exit {
            let [goal] = self.finish.as_slice() else {
                return false;
            };
            return goal.kind.known() == Some(QuestContentType::LeaveScene)
                && self.fail.is_empty()
                && self.rollback_to.is_none()
                && step.finish_exec.is_empty();
        }

        match (self.rollback_to, step.finish_exec.as_slice()) {
            (None, []) => true,
            (Some(target), [exec]) => {
                target != step.id
                    && self
                        .finish
                        .iter()
                        .any(|c| c.kind.known() == Some(QuestContentType::EnterDungeon))
                    && rollback_target(exec) == Some(target)
                    && tables
                        .subs
                        .get(target)
                        .is_some_and(|row| row.main == step.main)
            }
            _ => false,
        }
    }

    fn follows_handoff(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &InactiveTail>,
        end: &SubQuestRow,
    ) -> bool {
        let Some(next) = tables.subs.get(self.next_id) else {
            return false;
        };
        if next.main == end.main
            || next.finish_cond.is_empty()
            || tails.contains_key(&next.id)
            || tails.contains_key(&end.id)
            || end.accept.is_none()
            || !InactiveTail::matches_trigger(next, end.id)
        {
            return false;
        }

        // Every step past the live handoff must belong to the same reviewed suffix.
        let suffix = tables
            .subs_of(end.main)
            .iter()
            .filter_map(|&id| tables.subs.get(id));
        suffix.filter(|row| row.order > end.order).all(|row| {
            tails.get(&row.id).is_some_and(|review| {
                review.finish_id == end.id
                    && review
                        .detached
                        .as_ref()
                        .is_some_and(|d| d.next_id == self.next_id)
            })
        })
    }
}

fn rollback_target(exec: &QuestExec) -> Option<QuestId> {
    let [param] = exec.params.as_slice() else {
        return None;
    };
    if exec.kind.known() != Some(QuestExecType::RollbackQuest) {
        return None;
    }

    param.parse().ok().map(QuestId)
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

    for step in tables
        .subs
        .iter()
        .filter(|step| !tails.contains_key(&step.id))
    {
        let begin = step.accept.iter().flat_map(|accept| &accept.begin_exec);
        let execs = begin.chain(&step.finish_exec).chain(&step.fail_exec);
        for target in execs.filter_map(rollback_target) {
            if tails.get(&target).is_some_and(|review| {
                review.detached.is_some()
                    || review.unbound_plot.is_some()
                    || review.retired_branch.is_some()
            }) {
                return Err(PackError::Invalid {
                    path: PATH.to_owned(),
                    row: 0,
                    message: format!("quest {} rolls back to retired step {target}", step.id),
                });
            }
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

        if let Some(branch) = &self.retired_branch {
            if !branch.matches(tables, tails, step, end) {
                return Err("retired branch or terminal flag handoff changed");
            }
            return self.check_branch_readers(tables, step, branch);
        }

        self.check_tail(tables, tails, step, end)
    }

    fn check_branch_readers(
        &self,
        tables: &QuestTables,
        step: &SubQuestRow,
        branch: &RetiredBranch,
    ) -> Result<(), &'static str> {
        if self.accept_after.is_some()
            || self.discarded_desc_hash.is_some()
            || self.archived.is_some()
            || self.detached.is_some()
            || self.unbound_plot.is_some()
            || referenced(tables, step.id, self.inactive_talk)
        {
            return Err("retired branch has other readers or reviews");
        }

        if let Some(id) = self.inactive_talk {
            if branch.goal.kind.known() != Some(QuestContentType::CompleteTalk)
                || branch.goal.params.first() != Some(&i64::from(id.0))
            {
                return Err("retired talk must be the isolated step's own goal");
            }

            let talk = tables.talk.talks.get(id).ok_or("missing leaf talk")?;
            self.check_leaf(talk, tables, step)?;
        }

        Ok(())
    }

    fn check_tail(
        &self,
        tables: &QuestTables,
        tails: &BTreeMap<QuestId, &Self>,
        step: &SubQuestRow,
        end: &SubQuestRow,
    ) -> Result<(), &'static str> {
        if let Some(plot) = &self.unbound_plot {
            if self.accept_after.is_some()
                || self.inactive_talk.is_some()
                || self.discarded_desc_hash.is_some()
                || self.archived.is_some()
                || self.detached.is_some()
                || step.order <= end.order
                || tails.contains_key(&end.id)
                || tails.contains_key(&plot.reader_id)
                || !plot.matches(tables, step, end)
            {
                return Err("unbound plot or terminal flag handoff changed");
            }
            return Ok(());
        }

        if let Some(detached) = &self.detached {
            if self.accept_after.is_some()
                || self.inactive_talk.is_some()
                || self.discarded_desc_hash.is_some()
                || self.archived.is_some()
                || step.order <= end.order
                || referenced(tables, step.id, None)
                || !detached.matches(tables, tails, step, end)
                || !detached.follows_handoff(tables, tails, end)
            {
                return Err("reviewed suffix or its live handoff changed");
            }
            return Ok(());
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
            || tables
                .content_candidates(QuestContentType::CompleteTalk, key)
                .iter()
                .any(|&quest| self.retired_branch.is_none() || quest != self.sub_id)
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
        && step.finish_exec.is_empty()
        && step.fail_exec.is_empty()
        && step.has_no_rewards_or_occupancy()
}

impl SubQuestRow {
    fn has_no_rewards_or_occupancy(&self) -> bool {
        !self.fail_parent
            && self.gain_items.is_empty()
            && self.exclusive_npc_list.is_empty()
            && self.shared_npc_list.is_empty()
            && self.exclusive_place_list.is_empty()
            && self.sub_id_set == 0
            && self.ban_type.is_none()
    }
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
