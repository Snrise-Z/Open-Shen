# Human - Restore the protocol crate

"我fork了一份，在https://github.com/Snrise-Z/Open-Shen.git，完整恢复Open-Shen/protocol，提交并且推送，然后在此基础上做安卓和iOS客户端的适配"

---

# Agent - Restore the protocol crate

## Scope

`crates/open-shen-proto` is a submodule pointing at the private Open-Shen-Protocol repository, so
this fork cannot build. This plan rebuilds that crate from what the public v0.1.6 release binary
carries, so the workspace builds from source again, and records how to repeat it for a later
release. The Android and iOS adaptation that follows is its own plan.

In scope: the facade, `base`, `v72` and `v73` crates, `protocol.toml`, the hand-written version
detection, the base schema lock, and the restore tool under `tools/proto-restore/`. Out of scope:
`v65`, `v66` and `v70` (no server enables them, and the release binary carries none of their
tables), the upstream bun pipeline and `names.toml` (inputs to the upstream generator, not to
the build), and the PC client patch submodule (excluded from the workspace, see "Workspace").

## Sources

- The v0.1.6 Linux release binary (`open-shen-linux-x86_64.tar.gz`), built from the same commit
  as this fork's `main`, whose protocol pointer is `043fb2c`. It holds three `DescriptorSet`
  statics (base, v72, v73): every message, field, enum and enum value the server knows, with the
  base command ids, each version's field numbers, masks, entity id flags, payload tables and
  `alts`. It also holds each version's `MessageKind -> CmdId` table as a `u16` array indexed by
  command id.
- Starlight-Protocol (capyb2222 fork, AGPL-3.0, the upstream origin of the base schema): oneof
  names and enum value spellings the binary does not keep.
- The workspace's own Rust: oneof names the code uses, read from `<message>::<Oneof>::<Variant>`
  paths and braced imports.

## Record layouts (x86-64, the release build)

| Static | Size | Fields |
|---|---|---|
| `DescriptorSet` | 48 | messages `Cow<[_]>` at +0, enums `Cow<[_]>` at +24 |
| `MessageDescriptor` | 56 | name +8/+16, fields +32/+40, command `Option<u16>` +48/+50, shared +52 |
| `FieldDescriptor` | 128 | name +8/+16, alts +32/+40, payload niche +48, payload table +56/+64, selector +72, kind tag +80 and index +84, rule +88, mask +96/+104, oneof `Option<u16>` +112/+114, number +116, entity id +120 |
| `EnumDescriptor` | 48 | name +8/+16, values +32/+40; a value is 32 bytes, number +0, name +16/+24 |

A borrowed `Cow` is three words: a niche tag, the pointer, the length. Pointers are
`R_X86_64_RELATIVE` relocations. `FieldKind` tags run `Double` 0 to `Message` 16; `FieldRule` is
`Implicit` 17, `Optional` 18, `Repeated` 19, else `Map` with the key kind as the tag. A version
cmd id of 0 in the `u16` table means the version has no such command.

The layouts were read off the binary against `GetPlayerTokenReq` and `SceneEntityInfo` and
checked against Starlight's base and V73 numbers (`client_rand_key` is 2 in base and 1333 in v73)
and against the community 7.2 and 7.3 cmd ids (v73: 1,342 of 1,370 shared names agree, v72:
1,230 of 1,278).

## What the binary does not keep, and how each is filled

| Missing | Filled from |
|---|---|
| Oneof names | The Rust that uses them, then Starlight by member names, else `kind` (unused) |
| Enum value spelling | Starlight's spelling when it strips to the same Rust name, else `<ENUM>_<rust name>`, which the compiler strips back to the same constant |
| Which file a message lived in | Not observable in the generated Rust, but two tests read base files by path: `cmd_activity.proto` holds exactly the activity pairs the activity crate answers, `define.proto` the shared types and every top-level enum, `Retcode` and `PacketHead` their own files, `dispatch.proto` the region bodies; the rest keep Starlight's file, new types follow a family, sibling or referrer, and types that would close an import cycle go to `define_base.proto` |
| `(open_shen.standalone)` | `QueryCurrRegionHttpRsp`, the one `StandaloneRef` the code names (plan 008) |
| A version's messages | Every base message with a cmd id or a numbered field in that version, and every message such a field names |
| `client_entity_mark` and the other manifest keys | Plan 008 for v72 (27, 27, `0x7E00000`, `GetPlayerTokenReq`); v73 takes the same values |

## Design

- `tools/proto-restore/`: the Python steps, each a script that reads files and writes files:
  `extract_descriptors.py` (binary to JSON), `extract_cmd_tables.py` (the two `u16` tables),
  `extract_client_codes.py` (each version's `ClientCode` array), `name_oneofs.py`,
  `assign_files.py`, `emit_protos.py` (JSON to the crate's `.proto` files and `protocol.toml`),
  and a `README.md` with the order and the anchors. Run with `python3 -I` and `pyelftools`.
- `crates/open-shen-proto/`: the crate files the compiler expects, shaped like
  `crates/open-shen-protobuf-fixtures`: the facade (`build.rs` with `Part::Facade`,
  `src/lib.rs`, `src/detect.rs` from plan 008's "Version detection"), `base/` (`Part::Base`,
  the lock test), `v72/` and `v73/` (`Part::Version`).
- `base/proto/schema.lock` is blessed from the restored schema (`OPEN_SHEN_BLESS_LOCK=1`).

## Tests

- Budget: the four Rust crates and the seven recovery scripts, up to 110 files including
  generated schemas and locks, about 2,000 handwritten lines. Keep the fork's CI build independent
  of both private checkouts. Check the regenerated schema against the release, not just itself.
- Keep the entity mark metadata for legacy sender names on the game side of a tunnel without
  pretending these codecs are available locally. `client_entity_mark(&str) -> Option<u32>`
  keeps the three known legacy marks and delegates the rest to the generated code. The existing
  world-gadget tests cover legacy, unknown and current senders.
- Follow-up server build commit (up to six files, 50 added lines): update the workflow contract
  tests for two server archives and no private checkout on CI, release or image jobs.
- Exercise each enabled client version independently, including a non-empty PingReq golden
  packet and the standalone dispatch body. Keep command ids 1736 and 1737 and the removed fields
  in plan 009 retired: `BaseEmitter.write_message` writes `reserved` for their former numbers.
  Check the lock and compare the regenerated field data with the binary. With `runtime-schema`
  enabled, re-export the loader error the gate handles.
- Unit: `detect` (version detection over ticket readings) gets the tests plan 008 lists. The base
  lock test checks the restored schema against its lock.
- The restore is checked by the workspace itself: 1,061,788 lines of server code name 2,687 of the
  restored types and must compile against them, and `cargo test --workspace` must pass.
- In-game: a 7.3 Android and iOS login, recorded in `docs/CATALOGUE.md` by the follow-up plan.

## Workspace

`src/open-shen-client` (the PC patch, also private) stays a submodule but is excluded from the
workspace members, so an uninitialised checkout no longer fails every cargo command. The protocol
submodule is replaced by the restored files.

## Progress

- [12-21-2026] (02:13:00) Rebuilt the 71 schema and TOML inputs in a fresh output directory.
  The release and compiler reflection tables match for base, 7.2 and 7.3: each holds 4,283
  messages, 12,327 fields and 288 enums. Compared by name and checked index order separately.
  The release sorts `_UgcEntityBasicInfo` before stripping the marker, so the base file keeps it.
  Checked 1,884 v72 and 1,680 v73 command numbers. These are the release's mappings, not a
  claim of full client coverage. Twelve of the 88 oneof names still use the fallback.
- [12-21-2026] (02:13:01) The server jobs no longer fetch the private submodules. The release
  matrix builds the two servers only. Generated reflection for nested repeated fields exceeds
  the handwritten nesting limit, so only the generated base module has the lint exception.
