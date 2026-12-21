# Human - Story evidence

尽可能把能够确定性修复或者基本确定性修复的剧情都修复完，只留下那些需要强推测或者是全手写的暂时不处理

---

# Agent - Story evidence

## Scope

Build on 102. Repair evidence-backed problems in the 7.3 story routes without changing player
saves, faking objectives or assuming quest order is a dependency. Keep generated resource data
in the pack. Budget: at most 350 handwritten server and test lines, plus the reviewed resource
rows and scene manifests. Commit independent changes separately and deploy the verified set.

## Design and verification

- Check existing scene and block registration against the actual group files and scene bounds.
  Rebuild only unambiguous, data-only block lists; do not author gameplay functions. Use the
  existing scene reader to validate group reachability before and after.
- Use the existing `QuestInactiveTail` validator only for independently reviewed, unused tails.
  Check for references outside its indexes, including scripts, before opting any in.
- Compare missing accept rows with separate sources and concrete events. Do not infer a dependency
  solely from numeric order. Reject conflicting, early or cyclic activation and any regression.
- Check the client-version command and field mappings used by story progression. Require source
  agreement and a failing nonempty wire test for a correction. Do not equate encoding with UI.
- Compare the full gate, scripted walk, structure findings and unresolved group references against
  the deployed 102 baseline. Test the real pack with the Rust engine. Keep causality, missing
  prerequisites, branch selection, handoffs and reloads distinct from playback checks.
- In game, reserve checks for actor placement, actual trigger firing, client presentation and
  persistence not proved by the offline checks. Leave them open without a witnessed client run.

## Cases

- `Version::V73` must encode and decode the two parent lists and cancellation, quest offer
  deltas, batch reply, pause reply, quick launch update, chapter actions, hangout counts and
  story key counts. Require nonempty golden bytes for each shape and leave 7.2 untouched.
- Match the pack's explicit `POINT_START` and request board targets. Accept a one-step talk on
  its own completion event only if the talk in turn names that step as not received, like the
  matching official rows. Check alternative talks separately. Do not guess from step order.
- `inactive_tail::validate` may accept an internal state reader only when it is itself reviewed,
  downstream of the same terminal, in the same parent, strictly later, with only the reviewed
  trigger. Reject partial chains, outside readers, cycles, side effects and stale anchors. No
  exceptions for unreviewed steps. Keep the real talk dependency on 801209.
- Check 7.3 request-board accept/cancel wire IDs and tags. A request for a blocked parent must
  not consume a slot. Test refusal and unchanged board state, including the new-request flag.
- For a hangout, multiple results from one interaction can be alternatives only when the actual
  interaction graph terminates on distinct save points and their set matches the objective list.
- For an uncombined pair of talks, require both talks to depend on this live step and exactly
  opposite terminal outcomes of one other step. Each must finish the objective alone. Do not
  generalize this to an in-progress versus complete pair. Do not infer unrelated quest order.
- Validate block positions from each group's actual members, the scene rectangle, and one-to-one
  ownership. Do not register another scene's aliases or synthesize gameplay, triggers or actors.
- For separate combat groups reuse the pack's `133302761` last-death condition and action only
  for an existing single suite at the quest's own guide, with the actual key and no other sender.
  Require host state 2 and zero remaining monsters in the Lua VM. Test inactive states, partial
  clears, the exact key, matching registration and cleanup. Exclude duels, waves and partners.
- Check numeric collisions by type. A talk, global variable or named location can share a step
  number. Preserve all three. Replay 74034 through the 74127 combat handoff with clock, room,
  plot and talk events, inspect global 7403601 after reload, and replay story line 24 from unlock.
  Do not ignore an actual quest-state reader, nonempty guide, actor or effect on a reviewed step.
- In 74034 the opening talk requires a server offer for 7403401. Preserve its finished trigger,
  advertising it during 7403402 only for the corresponding talk. The two `nextTalks` paths join
  at 7403404. Bind their hidden markers to the selected talk while 7403401 is active. The two
  NPC orders have symmetric fail conditions: keep the captured first guard, require both NPCs
  before 7403411, and test both orders. Keep the upstream 7306405 condition as is.

## Progress

[12-21-2026] (21:00:32) Compared the paired 7.3 pack with 102 using `quest-report --json`,
`quest-report --shape --json` and `quest_chain_check` on the expanded script tree. Of 4,572
parents, 3,221 to 3,384 clear the gate. Of 4,536 walks, 2,511 to 2,670 both clear the gate and
reach an end. No prior pass was lost. The 82 blocking shape findings and 1,366 unresolved group
actions did not grow. A walk assumes external events and does not validate upstream access.

- The 163 newly admitted parents cover 116 hidden reward conversations, three hangout openings,
  14 requests and 30 parents with 121 inactive children. Of those, 158 reach an end. The other
  gain is 74127, already admitted before its combat group was wired. The five new admissions
  still waiting on Lua are 13019, 72161, 74053, 74098 and 75031. Keep 74087 and 74088 flagged.
- The real quest engine settled each of 119 qualifying talk events once even on repetition,
  started chapters 108101, 101501 and 108301 from eligible saves, and handled 18 outcome talks.
  Story line 24 ran from key payment through 1300807, including the talk counters, two clock
  windows and save reload. Both opening choices and both interview orders of 74034 joined at
  7403411. One route continued to the 7412709 hand-in, preserving global 7403601 across reload.
  This used an existing 7306405 completion. Its own parent lacks the 7306401 objective.
- The scene loader found 94 groups and 1,068 gadgets in 31 restored blocks. A sandboxed Lua
  probe exercised 13 combat scripts with controlled owner state and remaining counts, not live
  spawns. The two requests without groups (7466201 and 7466301) still fail the gate.
- Format, workspace Clippy, 20,098 workspace tests (57 ignored), 499 runtime-schema tests, 86
  real-pack quest tests, four Lua pack tests and 12 pack probes passed. The 7.3 codec has 12
  more commands and nine fields on existing messages. No new client checks were ticked.
