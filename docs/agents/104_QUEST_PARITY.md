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

[12-22-2026] (09:13:51) The next 7.3 route pass uses the same parent gate and the Rust walker,
not the 4,017-parent comparison above. It admits 3,496 of 4,572 parents, up 61. Gate plus end
rises from 2,724 to 2,779 with no losses. The 55 gains include 36 world, nine story, six Archon
and four event parents. Of 256 parents attached to 55 Archon chapters, 182 pass both checks and
15 still fail the gate. The 77 blocking shape findings and 1,366 broken group actions remain.
These are isolated checks with external events assumed, not cleared chapters.

- Two forced walks, 1019 and 73064, used to count an empty entry even when the gate refused the
  parent. They now stop without the actual guard. In-process checks used the expired schedule
  and all five prerequisites for 101907, and the actual region and nine distinct chest states
  for 7306401. A repeated opening did not count as a new chest.
- From a test save after 302617, the engine reached 400401 through 8009, 8010, 8011 and 8012.
  Six orders of clue collection included a reload. Both early and late clears worked. Recipe
  16008 (079#forge-and-combine-unlock-methods) rejected missing ingredients and consumed the
  recipe costs twice. The water hand-in required 120247 on both the direct and re-entry paths.
  The checks supplied scene, plot, combat and interaction events. They did not run a client.
- The two 7031 routes meet at 703127. The guided route still requires all six runes. Switching
  after zero to five pickups or collecting all six unaided led to 703137. A duplicated pickup
  did not advance the count. This does not establish the upstream train and character systems.
- Only 39 of the 137 missing accept rows in 7033 to 7037 had corroboration from chapter ends,
  scene rollback pairs, parallel options or other local relationships. The rest remain blocked.
  The isolated 14039 tail was rejected because 1403830 and 1403831 read 1403906. The pending
  client checks are QST-329 through QST-334.
- An empty-save replay ran first login and birth, the beach, the statue, the skill objectives,
  the crystal pickup and Amber's conversation to 35404. Separate saves for 383 and 388 reached
  their ends with plot parameter zero. Whether the client sends zero at those points remains open.
- Format, workspace Clippy and the workspace tests passed (20,109 passed, 57 ignored). The
  expanded pack passed 91 quest tests, four Lua checks and the quest, cycle and craft goldens.
  The ten route probes and six scene-script cases ran offline. No in-game check was ticked.

[12-22-2026] (12:55:35) The veteran profile and the independent story entries are separate pack
choices. The new regional policy supersedes the earlier restriction on opening Fontaine. It keeps
801212 as a handoff and adds the chapter's rank as an independent route. It never credits an
upstream quest. Removing `Server/VeteranStart.json` stops the login grants, not the regional
accept rules, and does not undo progress already saved.

- A fresh login with the profile supplied 634 feature and guide states, 873 permanent waypoints
  and 84 statues in 12 world scenes, one free realm, a deck and 11 starter item types. A spent
  bait stayed spent after a save and restore. The beach, statue and skill sequence reached Amber.
  Packs without the profile retained the regular city and opening checks.
- The regional replay used 14 ranks from 1 to 60 with the historical activity ended. It checked
  eight first steps in seven regions, a restore at rank 40 and live level changes at 18 and 23.
  At rank 35 the last Caribert talk left Fontaine waiting for its chapter rank. At 60 the entry
  was already available, but still required its own conversation.
- The six restored Liyue commissions were drawn by the normal refresh from saves with and without
  the required variables. Only the eligible saves drew them. Both deliveries used the actual
  item-giving handler. Separate assigned cases covered the other combat choices, a failed timed
  run followed by a retry, and three distinct quiz questions. No quest was forced to finish.
- Variants sharing an initial dialogue or incompatible conditions were checked separately from
  conversations that change their own conditions. In 15019 all six witness orders still required
  three interviews. The two luggage orders in 73294 consumed both bags and the sketchbook, but
  the test started partway through that parent. The earlier entrance is still unverified.
- Of the 73 previously blocked or stalled cases with an unassisted comparison path, 13 received
  changes, 23 kept their existing behavior and 37 lacked enough evidence to change. The broader
  pass included other parents with matching battle events or mutually exclusive talks.
- Of 4,572 parents, 3,503 pass the gate (up seven) and 2,790 pass it and reach an isolated end
  (up eleven). Neither set lost a parent. Blocking shape findings fell from 77 to 71, with 1,366
  broken group actions unchanged. The 256 Archon parents still have 15 gate refusals and 182
  passing both checks. Independent entries do not repair the 98 missing accepts in 7033 to 7037.
- The server passed format, workspace Clippy and 20,118 tests, with 57 ignored. The 22 offline
  route cases and 22 controlled Lua cases cover state changes and event matching, not live combat,
  movement, cutscenes or UI. ACC-393, ACC-394, QST-335 to QST-339 and HOM-112 are pending.

[12-22-2026] (14:34:41) The Archon pass follows the 55 chapter rows, including the row with no
start, and their 256 direct parents. It distinguishes an admission failure from a missing event
source and from a client sequence the isolated walker cannot reproduce.

- The last two acts have 115 live rows and 22 explicitly discarded rows. The pack adds 76
  inferred guards to the 39 previously supported ones, preserving every objective and rollback.
  The four uncertain encounter windows require both the previous actual event and the matching
  phase variable. No phase is cleared by entering the room. The archived records must form a
  complete suffix after a real handoff into a different parent. The opera's separate pair of
  duplicate conversations must belong to earlier active steps. Seven altered reviews were
  rejected, including stale failure cleanup, a new reader and a missing suffix member.
- One test save with 702804 complete went from 703314 to 703723 through all five parents. The
  replay supplied plot, talk and scene events, plus 703316, 703330, 703332, Q703604 and Q703704
  through Q703707. That replay supplied the eight Lua events directly. It tested the quest
  engine, not the chase, training stage, monster wave or boss fight.
- The replay caught two failures past the admission check. Trial rows can select a one-based
  candidate skill depot instead of a depot ID. Both travelers now have four, one and two team
  members in the tested phases. Failing the fight released the team and returned to 703730.
  The final global flag list used to fail integer parsing. All three writes now survive a reload,
  and a malformed list cannot partially advance the story.
- Other checks covered the prison morning choices, three distinct spotlight counts on the same
  signal, both outfits, named owner dungeon entry, the two Rerir callbacks, the race's three
  pickups and turn-in, the Snezhnaya introduction through equipping the glasses, and both contact
  dialogue phases. The menu and ability train paths now count a successful spawn or move, not
  an attempted call. The console path remains separate.
- Of 256 direct Archon parents, 253 pass the gate (241 before), 191 also reach an isolated end
  (182 before), and 166 of those have no broken group actions (162 before). The 62 admitted
  stalls include previously refused parents. No previously passing parent was lost. Three gates
  remain: 502434, the TPS avatar at 701215 and 702519. The 185 missing group actions and five
  blocking shape findings in those chapters did not change.
- The expanded pack passed 93 quest tests, four Lua tests and three loader checks. There were
  39 offline route cases and 36 controlled scene cases across the three passes. The workspace
  passed 20,129 tests, 57 ignored. Two early replays also distinguished plot zero from the quest
  ID and exercised the plot-before-talk order. The actual client order remains unobserved.
- Reopened QST-59's two train checks. QST-340 through QST-344 cover the new routes. None were
  run against a client.

[12-22-2026] (16:44:44) Story interaction and cross-parent replay pass:

- The new profile's beach save reached 31101 in three temple orders. The exit and hidden
  cutscene in 307 listen together for the single plot after Kaeya speaks. The Natlan statue
  takes the discovery flag's failure branch or the first discovery, never two identical talks.
- Selection plots can remain open across visits. `QuestPlotChoice.json` checks the flag each
  plot writes against the other parent's active choice windows. A second pending plot cannot
  open another country during a visit. An unbound, hidden plot after the only terminal can be
  excluded from admission only by an explicit review of its lack of effects, readers and
  rollback targets, the terminal's writes and another parent's consumption of its flag.
- Both country orders reached 703314 after the four selections and an intermediate reload.
  One continued through 703723 and another reload. Verifying talk eligibility revealed 702608
  could not open while 702627 waited for a later cleanup. The fragment objectives remain.
- The production probe used the real interaction, gallery, group, worktop and quest plugins.
  It paid one blank, timed out, retried, accepted three separate landing callbacks, collected
  one product and delivered it. The callback inputs came from the test. A separate multi-day
  replay exercised both investigations and both nightly summaries, supplying the arena outcome.
- Formal shooting avatar ownership now follows the born traveler at the configured initial
  level without appending to a preset. This satisfies the specified-team check. It does not
  establish separate gun ownership, ammunition, weapon sync or the tutorial's transition timing.
- The expanded pack admits all 256 direct Archon parents. Of these, 195 reached an isolated end,
  up from 191, with no previous pass lost. Four blocking shape findings and 185 broken group
  actions remain. The 61 isolated stalls include paths requiring external chapter state.
  Admission is not proof of a working scene. See [encounter transitions](079_SERVER_DATA.md#story-trial-encounter-transitions)
  for the eight late gameplay inputs that still need scene controllers.
- A forced test assumed the first sorted step was the entrance. That started 6027 at an
  optional guest counter instead of the festival. The test now uses the sole indexed entrance
  when one exists. A separate normal acceptance test checks that visiting precedes the counters.
- The workspace passed 20,135 tests with 57 ignored. The expanded pack passed 96 quest tests,
  21 game tests, four Lua checks, the share loader and three resource checks. The independent
  probes passed 58 route cases, 59 controlled script cases and three game-plugin checks.
  Eleven invalid overlays were rejected. QST-345 through QST-350 record 16 new client checks.
  None were run against a client.

[12-22-2026] (20:59:08) Story scenes and war map choices:

- The missing accept handler for `ABYSS_WAR_LEVEL_STATE_EQUAL` reads the persisted level map.
  A limit region with the same number cannot satisfy it. For choices with guarded successors,
  an early or repeated map request cannot start a competing option. Levels outside these choices
  retain their old behaviour. The map and story overlays need to ship together.
- A fresh engine replay covered all eight combinations of three binary selections, including
  a relog during the first rescue, the other rescue after level 13 and the later shared talks.
  This exercised the real map handlers. Enemy defeats and the balloon landing were supplied
  inputs in that replay. The old observation of plot before talk still explains the four early
  shape findings. No content was dropped or accepted by wildcard to silence them.
- An isolated game world ran actual worktop requests, three experiment groups, the shrine
  gallery, the first two opponents of 502408, shield and enemy objectives, the three spotlights
  and their two guards, and ten battery pickups followed by delivery. Scripted event inputs
  included damage, gadget states, landing callbacks and region crossings. The tests do not
  establish physical movement, client ability delivery, enemy AI or visual placement.
- Across 508 direct Lua finish conditions, 312 had a literal call and a block and registration
  candidate before the changes, 365 afterwards. This is a source inventory, not a count of
  working quests. Dynamic calls can hide a sender and an indexed group can still fail to fire.
  See [scene evidence](079_SERVER_DATA.md#story-devices-flight-curves-and-encounter-rosters).
- The updated overlay changes 99 rows across 28 parents. The 256 direct parents retain their
  original objectives. Admission stayed at 256, isolated finishes rose from 195 to 207 and
  finishes without broken group references from 169 to 175. No previous finish was lost. The
  49 remaining stalls include 37 spent inputs, seven unmet content predicates, four talks and
  one cycle. There are still 185 broken group actions.
- The workspace passed 20,137 tests with 57 ignored. Independent checks passed 65 route cases,
  133 controlled script cases and 16 game-plugin cases. Two more plugin comparisons reproduced
  the missing cave operator and prison room group on the previous pack. Both responded to the
  correct menu choice on the new pack. QST-351 through QST-356 add 16 client checks. All are
  pending. The eight late-stage signals above remain external to the ending replay.
- The encounter review covers a fixed set of 75 signals. The main choice in 3022 and a win in
  the paid arena retire three unused listeners by their original failure paths. No extra choice
  or bonus result is sent. The other 72 have server handlers, including partial ones. This is
  not a count of playable steps. An ability callback supplied by a test is not proof the client
  can produce it. The final pilot, trial transitions and area movement still need client checks.
- The solo entry handler reads the panel from the dungeon instance. Only a single destination,
  matching title, active single Lua goal and matching leave failure can trigger that goal before
  the ordinary scene change. The gadget death event exposes the killing ability in `param_str1`
  so a script removal or another skill cannot stand in for a bomb. See
  [entry and battle phases](079_SERVER_DATA.md#story-entry-and-battle-phase-signals).
- The pack changes 72 accept records in 24 parents without changing the 256 original parent
  files. All 256 remain admitted. Isolated finishes rose from 207 to 220, those without broken
  group references from 175 to 180. No previous finish was lost. The 36 remaining stops include
  25 spent inputs, six unmet conditions, four unopened talks and one cycle. The four structural
  findings and 185 unresolved group actions remain. The walker cannot follow the named panel
  handler or every indirect script call, and can supply events a client might never raise.
- Workspace: 20,139 passed, 57 ignored. The separate regression runs cover 65 routes and 63
  game-plugin cases, including the original 18. The new checks exercise real buttons, timers,
  team changes, platform arrivals and enemy deaths. Some inputs are external: region crossings,
  rotations, damage, actor state changes, skill calls and the dream QTE phase. That fixture did
  not establish a flight curve, end fight movement, level-bank callbacks or wave scheduling.
  QST-357 through QST-364 added 21 pending client checks.
- [12-23-2026] Four early replies can now survive a save between the conversation and the end
  of the plot. Only the next hidden step can use its own finished plot's saved reply. Earlier
  saves without that evidence do not gain an invented conversation. Solo dungeon 164 can also
  match the exact panel unlocked by the active step before departure would trigger a rewind.
- The linked station quest 77134 now passes review. The pack identifies 27 retired steps by
  their original goals, orders, description hashes and effects. A live exit still has to write
  the precise flag the other parent reads. Five modified packs with mismatched or incomplete
  reviews were rejected. The station plot, four battles, train investigation and final talk are
  still separate. The actual terminal value survives saving and restoring the same player.
- The resource changes cover 162 records across 46 parents including two linked world quests.
  All 256 Archon parents remain admitted. Independent finishes rose from 220 to 228, those
  without broken group actions from 180 to 183. No previous finish was lost. The 28 first stops
  still include hidden listeners, cross-parent choices, inventory, plot zero, the four talk
  guards and both kinds of solo panel. There are still four structural findings and 185 group
  references to review. The counts do not measure how far a player can get on a phone.
- Workspace: 20,143 passed, 57 ignored. Separate replays passed 73 quest and save cases, 84 game
  cases plus the last lamp and bank desk, 44 controlled Lua cases and four pack compilation and
  extraction checks. Advancing real platform timers while moving the owner reproduced unloading
  of both the balloon and the shield. Both routes now finish with changing view anchors. The
  replays supply positions, combat damage, ability and puzzle inputs, not client observations.
- QST-365 through QST-374 added 27 unticked checks. Three initially waited on
  [northern battlefield data](079_SERVER_DATA.md#story-travel-and-the-northern-battlefield).
- [12-23-2026] An arrival replay missed an earlier refusal: with the owner still on the
  previous run's player list, `PlayerEnterDungeonReq` returned 1101. A solo continuation now
  records the actual door, keeps the first exit across a quit or logout and restores the old
  member on refusal. The live panel still has to match the trial goal, the battlefield pair
  or a mirror step's paired unlock and lock with an explicit scene or unique quest landing.
  The shared race panel cannot select the light trial from a race objective.
- The board lobby, named trial, four battlefield shortcuts and 30 mirror step/door pairs passed
  server replays with the four scene handshake requests. This includes both entry stages of
  the dream. The existing login rewind replays begin actions when the actual prerequisite is in
  the save. A missing predecessor is not restored by force. The distant mirror panel for the
  light trial still needs a client check from the guide position, not just from the panel.
- The pack pairs door actions on 40 steps with their locks and updates six other steps. Four trial
  members fight on the train and one follows the traces. The chase still needs the plot. The
  sled ride checks its rider at every stop and renews missed prompts. Earlier tactical phases
  are not the train battle. The ring check uses the server clock and the dragon's claw needs a
  living target at the health floor. The lamp needs both the hit and the owner's release.
- Both native rail outcomes were exercised via the granted ability. A local switch ride also
  visits the four rail anchors before the barrier. The flight starts near the preceding talk,
  provides a deck across the target banks and restores a fresh block after an uncredited clear.
  Ten blocks each took six original 17% hit notifications after one owner collision. The real
  fragment and team action are separate. No phase was injected. Neither original curve is known.
- The training device spawns fused bombs. The final fight uses the original actor and team
  ability sites through the four sector commits, orbs, exit, loading, conversation and last
  form. The local tide can charge the boss with 40 combat kills. The count alone never finishes
  the quest. The active last form's end signal after its wave starts is authoritative. Tests
  supplied movement and combat inputs. They cannot verify phone targeting, bomb attribution,
  boss AI, the missing gallery support groups or cross-sector travel.
- QST-375 through QST-379 add 14 pending client checks. Two QST-374 checks now have local
  controllers to try. Tactical battles still await original data. No client checks were run.
- Workspace: 20,149 passed, 57 ignored. Separate checks passed 108 game-plugin cases, 73
  save and route cases, 113 standalone Lua cases and four full-pack Lua tests. All 256 Archon
  parents remain admitted. Isolated finishes rose from 228 to 229 with 7033, with 183 free of
  unresolved group actions. No previous finish was lost. The remaining 27 first stops include
  cross-parent choices and hidden listeners. There are 179 unresolved group actions and four
  structural findings. These counts are not a mobile completion rate.

[12-23-2026] (16:28:00) Story inputs and encounter recovery:

- Reviewed the 4,267 children of 256 direct parents, including 508 Lua finish conditions.
  A block file alone did not make 703007 playable. Scene 3 omitted block 3720. The conversation
  now brings in the four partners and trial 235 separately from the nine actual attackers.
  Forty single-wave objectives with 170 original enemies now start at the matching objective.
  A live opponent's entity distinguishes a defeat from a stale or noncombat disappearance.
- The vault talk removed up to two cards but did not check admission. The desk and cabinet
  now give one each through their own completed pickups. The reader checks both objectives so
  an older recorded desk interaction needs no fabricated item. The alarm starts its eleven
  guards only after the conversation. Both pickup orders reached the following talk in replay.
- The shooting traveler now takes the field without joining a preset. The original dungeon
  release, leaving and defeat restore the team. Re-entry checks the recorded unlock and live
  objective. Both drawings need their real chest interactions. Train doors return to a closed
  state with a usable button. Opening the door is still a separate action.
- The ferry and three guide worktops preserve the original plot and actual dungeon doors.
  The race keeps the four gate pairs separate from its plot and reaches the underground talk
  after the hidden listener fails. The festival replay used ten configured self-breaks and
  the follow-up reply. It did not test a natural timeout. Three battlefield galleries recover
  their controls without providing a tactical victory. The final gallery has its support
  groups and a bounded landing recovery. See [remaining data](079_SERVER_DATA.md#vault-cards-the-shooting-lesson-and-festival-rings).
- No original parent goal changed. All 256 still pass admission. Independent finishes rose
  from 229 to 231 (4005 and 6027), 185 without missing groups. No previous pass was lost.
  There are 25 first stops, four talk findings and 177 unresolved actions on 91 groups in
  50 parents. All match finish or failure actions. A follow-up can still depend on them.
- Workspace: 20,151 passed, 57 ignored. Pack checks: 98 quest, 21 game, four Lua, three load
  and one share check. Separate runs passed 73 save and route cases, 166 game-plugin cases and
  162 standalone Lua cases. Replays supply positions, combat inputs and plots. QST-380 through
  QST-385 add 16 pending client checks. No mobile playthrough was run.
