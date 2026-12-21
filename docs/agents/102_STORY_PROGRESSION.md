# Human - Story progression

我需要以完整游玩为目标进行修复，能够通过静态方式验证修复的就优先通过静态方式验证修复，因为真机播放剧情的效率过低。

---

# Agent - Story progression

## Scope

Target natural progression, not a larger count of finished quests. Check the real 7.3 data, the
ordinary accept path, the event that ends a step, the next entrance and saved state before asking
for any client run. Never force a step past the failure being tested. Leave deployment and player
data alone. The first slice is the four reviewed empty tails, within 14 files and 400 lines across
the server and pack. Do not apply a blanket rule to hidden steps, empty objectives or `99902`.

## Evidence

A missing finish condition blocks the whole parent. An empty counter list would also satisfy the
normal finish evaluation if the gate alone were relaxed. Neither behaviour is appropriate for an
unused record. The following 7.3 records occur after the real terminal, have no objectives, rewards
or actions, and no recorded quest-state consumer needs them. The last number is the original
accept trigger. Keep the original data, including same-numbered talks and ShareConfig records.

| Parent | Terminal | Inactive record | Trigger | Verification target |
|---|---|---|---|---|
| 18000 | 1800027 | 1800029 | 99902 | Dainsleif, then 800001 once its other requirements hold |
| 12012 | 1201206 | 1201207 | 99902 | Yoimiya, then 1201310 |
| 11009 | 1100903 | 1100904 | 99902 | The discarded storyteller objective, not talk 1100904 |
| 5022 | 502208 | 502202 | 502208 | The test objective after the actual end |

These classifications are inferences, not observations of the original server. Do not include
101907 (101901 needs it), the linked 8012 branches or the working 398 counters. The Dainsleif
ShareConfig has a rewind entry with an NPC, so client restoration still needs a spot check.

## Design and verification

- `Server/QuestInactiveTail.json` is optional. Validate each `(subId, finishId, acceptAfter)`
  against the loaded pack before making it inactive. Reject duplicate, stale, live, referenced
  or effect-bearing records. No quest IDs in the runtime policy. `QuestTables::is_inactive_tail`
  is the same lookup for the gate and live acceptance. Keep rows addressable for saved state,
  exclude them from entrances and do not accept or mark them finished, even on a live parent.
- Unit-test the validator and the negative cases. Test the real 7.3 gate with and without the
  overlay. Exercise normal entrance conditions, the real final talks and downstream acceptance
  from isolated quest snapshots. No changes to the walker or its assumptions to improve scores.
- Compare the entire gate, shape and scripted chain reports with the unmodified input. An
  assumed client event, especially a plot, talk, scene change or Lua trigger, remains unverified
  in game. Reserve device checks for those transitions, actor placement, UI, and reloads.
- Later slices: verify shared-talk event ordering in 1014, 1015 and 2009, then the 8012 branch
  closures and 4004 progress signal. Test resource changes individually before combining them.

## Reproducing the checks

Point `OPEN_SHEN_TEST_PACK` at the unpacked version folder, not the file above it. The two story
checks require `Server/QuestInactiveTail.json`. From the server root:

```sh
cargo test -p open-shen-resources --lib -- tail
cargo test -p open-shen-player-quest --test pack -- reviewed_tails yoimiyas_last quest_398_s_counters
cargo run -p open-shen --bin open-shen -- quest-report --pack "$OPEN_SHEN_TEST_PACK" --json
cargo run -p open-shen-player-quest --example quest_chain_check -- "$OPEN_SHEN_TEST_PACK" "$OUT" "$OUT/chain.json"
```

Use a fresh `OUT` directory per run. The Yoimiya check supplies the two external Lua signals to the
real quest engine. Group 133220126 has sites for both, but the test does not run the scene.

## Progress

- [12-21-2026] On `7.3.0+202612152045`, 86 pack tests passed. Only the four reviewed parents changed
  gate result (3,217 to 3,221 startable). All 4,536 raw walks and the 3,304 shape findings stayed
  unchanged. Startable and reaching the end rose from 2,507 to 2,511. Both directory and ZIP
  reported the same gate. This is not a client pass. Main 5024 still blocks chapter 1504.
- [12-21-2026] Separate offline checkpoint probes: talk 102510 set global 10006 and started both
  1800001 and 1100901 only on the reviewed pack. The talk and plot sequence in 11009 reached
  1101301. Starting inside already live parents, the Dainsleif and Natlan end probes passed with
  either pack, as expected: the gate controls entry, not an existing parent's children. Dainsleif
  ended once without unlocking 800001 in a save lacking its other prerequisites.
