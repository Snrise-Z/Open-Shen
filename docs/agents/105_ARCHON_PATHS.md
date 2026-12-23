# Human - High Level Summary

把魔神任务里余下全部会卡关的地方都修复好，注意是全部。

---

# Agent - High Level Summary

Check the 55 chapters against the current 7.3 pack, including branches, inter-parent handoffs and recovery after interruption. Start from the 256 parent definitions, not just the first reported stall. Trace the 508 Lua goals, the unresolved group actions, and the in-world inputs behind the route replays. Distinguish disabled branches, optional outcomes, cross-quest state and missing gameplay. Keep original completion, failure, rewards and saved checkpoints. No synthetic victories, automatic plot replies or save edits.

Budget: about 80 resource paths and 20 server or documentation paths, split into independent changes of a few hundred lines each plus table data. Use existing group scripts, quest acceptance overlays and runtime event handlers. For each change specify its inputs and state transitions before writing the failing checks. Test re-entry, bad inputs, retries and success through pack and plugin replays; compare admissions, exits, unresolved actions and structural warnings. Separate phone-only observations in the catalogue. See 079#story-travel-and-the-northern-battlefield for the server-side wave data limits.

## Battlefield design

For 703311, 703319 and 703325 the gallery has no duration and no opponents. The only success path calls StopGallery *after* the plot. Break that dependency without sending a plot: start local waves at the existing owner-only gallery entry and stop the gallery successfully only after the live combat roster is defeated. Keep the original plot mandatory for progression. Use the local hound types from the adjacent blockade and SCRQ enemy pieces 11 and 12 at the three distinct guides. Placement and wave sizes are reconstructed.

`beast_tide.waves` lists group monster config IDs. `defeat_invader(context, evt)` checks the active quest and gallery, current entity and death reason; replace a non-combat loss. Advance melee waves after a clear, and ranged reinforcements by the camera's three stage times. The camera watchdog, interrupted galleries and early departure remove outstanding actors and give no victory. Exercise these orders and wrong/stale events in the pack runtime before testing actual phone targeting, gallery exit and the separate conversation.

## Encounter and prop design

Exercise guarded stages 600310, 602223, 602310 and 701713 on their actual rosters. Match the two native encounter callbacks to the current boss; preserve combat clears and allies. Attach `ANY_MONSTER_LIVE` tracking to opponent config IDs so a replaced entity or a silent action cannot consume the fight. At 600115 keep one credit per live opponent and let a missing opponent return without changing the score. At 201008 and 101103 check the variant where the prior optional plot has not armed the next battle or the camp is empty. Keep the previous waves, combat and NPCs.

At 502605 the quest guide requests indwelling. Register the matching dynamic group before its existing removal, and offer an unoccupied local 45003041 as in nearby group 133509636. Test real boarding, leaving before the conversation, the original rollback, and the required talk while riding. Separately exercise matching share-config prop creation and interactions. Actual mobile prompts, timing and visibility require in-game checks.

## Dynamic activation design

`register_dynamic_group(&mut ExecCx, &QuestExec)` may issue a refreshing registration for a dungeon only when the owner is there alone and `WorldReads::group_scene` maps that group to the same scene. Keep non-player scene rejection, ordinary world and room handling, and the existing paired-list semantics. Unit-test the owner case, guests, multiplayer, a foreign group and the wrong dungeon. Exercise the 500109 podium and 801010 water pickup through real group and interaction dispatch. Check the 303108 boss after the lead-in plot and again after re-entry. Restore required earlier registrations at active checkpoints with `REGISTER_DYNAMIC_GROUP_ONLY` before their notifications, not by replaying unrelated quest actions. Test that the follow-up exit releases them.

## Plot recovery design

At login save the unfinished rewind target's `early_talk: Option<TalkId>` only for a matching `reply_plot`. Restore it only if the same plot is reaccepted unfinished. Do not carry a reply through an explicit rollback, earlier checkpoint or failed acceptance. The pack test must run login hooks, not stop at deserialization. The time lock at 101607 requires the original 101609 conversation window to be open. Test both arrival orders.

`QuestAcceptRow.fail_exec: Vec<QuestExec>` appends server-side failure actions using the same duplicate and ordering rules as finish actions. The parser test must show original cleanup is first and success is not changed. For 60017, 400105 and 701703 only, abort goes back to the existing same-parent rewind point, without awarding the objective. An abandoned laboratory listener must not cause a second exit rollback. Keep both failure and success inputs for the live steps.

## Workshop and prison design

Restore the trial roster in 600407 through 600409 using the mirror lock corresponding to the original three failure releases and the book conversation. Register the workshop props before their original suite change or removal, including an empty second suite for the arrival interaction. Check that only the two matching worktops and then the book conversation move the objectives, on initial entry and on a resumed step.

Route the repeat afternoon choice in 4015 to the existing paid machine shift during the betting investigation. Keep the evening summary behind the report. Do not consume the paid break when the balance cannot open it. Use the real conversation graph and work and boxing actions in a replay at both the exact early purchase balance and the later fully funded balance. Check the mobile interaction and resulting prices separately.

## Trial pairing design

Check every trial removal in the 256 parents against the grant, failure cleanup and neighboring active steps. Restore missing grants at the first step of each unambiguous window. Use the existing lock action only for a locked window, and retain the normal party for a supporting trial. Match 3022 and 3031 to their own release IDs instead of another trial. Verify each active trial against the pack via `TrialAvatar.trial_id`, with real step dispatch including the existing failure cleanup; explicitly check the exit and next avatar in the memory and workshop. Do not lend a trial solely because an unrelated hidden branch removes one.

The first pass lost every locked trial at the end of the acceptance drain, including the workshop. `grants(exec: &QuestExec, trial_id: TrialId) -> bool` must match the same single, batch, V2 and mirror forms as the actual granting executors. Test the ignored V2 prefix, non-matching IDs and empty locks, and the current branch's grant IDs. Do not keep a trial on removal, failure or parent end.

## Verification

- [12-23-2026] (18:56:00) Compared all 256 original parent files byte for byte and 4,536 single-parent walks. No admission or reachable exit was lost. The 25 isolated stops, 177 missing-group actions and four talk warnings remain visible. The walker does not exercise group activation, an actual equipment swap or login rollback.
- [12-23-2026] (18:56:00) The workspace passed 20,157 tests with 57 ignored. The integrated scene replay passed 189 checks. The repeat work routes reached 401802 with 10 machine reports each, including the attempted break after an early purchase. These are controlled replays. The independent bathing signal on 500203 is unconfirmed; 500204 and 500205 do not require it. Phone checks remain open under QST-386 to QST-390.
