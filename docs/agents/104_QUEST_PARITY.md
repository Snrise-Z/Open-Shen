# Human - Quest parity

对照gameserver独有的原生可完成任务来完整修复Open-Shen的原生可完成任务

---

# Agent - Quest parity

## Scope

Start at 103. Freeze the 454 parent IDs from the unassisted comparison. Keep the comparison
rules, including no completion for an empty objective, unchanged. Recover genuine prerequisites,
choices and actions, not a weaker version of a quest or a jump to the next step. Budget: about
350 handwritten Rust and test lines in the first pass, plus reviewed pack entries and notes.

## Design and checks

- Separate disabled branches from live companion steps in an optional `Server/QuestSupport.json`.
  A review binds `subId`, `acceptAfter` and a different real `finishId` of the same parent.
  Reject duplicate or stale reviews and never retire a live objective. A disabled record must
  require the unused 99902 route, itself behind 99901 and failure of 35724 with no failure goal.
  Keep its data for old saves, but do not draw, offer, accept or settle it.
- A companion has a real trigger, is hidden, has no completion, failure or reward, and stays
  live until parent cleanup. Keep its begin actions. `QuestTables` indexes these two roles;
  the gate still checks handlers, other steps and unknown rows. `check_state` must not issue
  a finish for a companion. Test loading, bad anchors, live dependencies, ordinary entry,
  reload and terminal settlement. Exercise 73025 with its three independent objectives.
- Compare the current client goals to legacy guards, actual senders and mutually exclusive
  alternatives. Require independent evidence for edits; preserve actors, combat, inventory,
  schedules, timestamps and dialogue choices. Do not transplant broad level-only catchalls.
- Rerun both full comparisons and reject loss of a previously passing route. Use in-game checks
  for actual spawns, navigation, timing and UI. Keep simulated results separate from device runs.
- For data-only changes test the matching and opposing dialogue outcomes, the two real mountain
  region signals, inventory 100768, the ruin escape signal, and the desert chapter handoff.
  Preserve the 7.3 clock and plot steps even where an older route lacks them. Require the
  existing disabled guard and an explicit retirement label before replacing a stale seed.
  Run both original and corrected sender indexes on the baseline and the candidate; do not
  count newly recognized pre-existing scripts as restored gameplay.
- Check 3022 against actual option 64 on 2001, not the decoys. 302249 explicitly fails on that
  signal. Restore the parallel talk listeners before both performances, preserving the real
  dungeon and global phase guard. Verify both dialogue paths, wrong signals and the next plot.
  Check 4004 with the registered pickup group and three items, 73219 with its actual option,
  and line 26 against the personal line's level, key and required quest. Do not promote a
  bare adventure rank from the old server as a substitute for any of these.
- For the Irminsul exit and Xavier's two routes, check the original alternative triggers. In
  13021 the four interview talks are conditioned on the waiting step still running. Require the
  two distinct readers and one of the two mutually exclusive responses from the third, or the
  existing timeout or range exit. Follow the waiting step rather than the optional marker.

## Results

[12-22-2026] (02:30:49) The pack changes six missing guards, 39 existing accept rows, two empty
markers and one reviewed tail. Of the 100 support records, 86 stay inactive and 14 run as
companions. The trials kept all original 7.3 steps and all nonempty finish objectives.

- The old comparison missed 24 dynamic Lua keys. The same modules and active groups were checked
  on both runs, including the farm's interaction cost. The original index recovers 279 of the
  454. The corrected index recovers another 40 through newly reachable prerequisites and finds
  15 that already passed before this change. Of the 319 new candidates, 314 also reach the end
  under the independent Rust walker. The five disagreements are 3031, 70104, 70141, 71042 and
  73063. The shared simulator assumes some external systems. Neither result is device coverage.
- Across 4,017 common parents, the corrected model moves from 1,105 to 1,427. This includes
  three gains outside the target list. No previously passing parent regressed. The Rust gate
  moves from 3,384 to 3,435 and gate plus end from 2,670 to 2,724. Blocking structural findings
  fall from 82 to 77. The 1,366 missing group actions do not change.
- Of the 120 still open, 84 have no simulated entry, 31 are blocked by the gate, four stall
  and 12045 hits a simulation loop. Keep the actual 801212 prerequisite on 4004. Do not use
  adventure rank alone to replace it. The 7321912 mechanism now advances, but 7321964 still
  names a missing door config. Do not use 13022's explicitly discarded exit as a new ending.
- Format and workspace Clippy passed. The workspace passed 20,103 tests, 57 ignored. The final
  real pack passed 88 quest tests, four Lua tests and 25 focused offline checks. No physical
  client run was made. QST-323 through QST-328 list the pending in-game checks.
