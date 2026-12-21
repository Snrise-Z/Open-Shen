# Index of `open-shen-proto/`

The client protocol: the facade, the base crate and one crate per client version, restored from
the v0.1.6 release binary by `tools/proto-restore/` (plan 100).

## Notes

<!-- Human-written. Agents read this section and never edit it. -->

---

- `base/`: `open-shen-proto-base`, `Part::Base`: `proto/` holds the base and shared files
  (`define.proto`, `retcode.proto`, `packet_head.proto` shared; `cmd_*.proto`,
  `define_base.proto`, `dispatch.proto` base), `proto/schema.lock` and `tests/lock.rs`.
- `build.rs`: `Part::Facade` over the enabled `v72` and `v73` features.
- `protocol.toml`: The manifest: `v72` and `v73`, entity id shift 27, client mark `0x7E00000`,
  `GetPlayerTokenReq` as the first packet.
- `src/detect.rs`: `detect`, `TicketReading`, `DetectError`: the session's version from the
  decodes of its first packet and their tickets.
- `tests/versions.rs`: Manifest, first packets, version strings, entity id shifts, region replies
  and 7.3 golden bytes for quest history, hangouts, story keys, pause and city request actions.
- `v72/`: `open-shen-proto-v72`, the 7.2 client: `proto/cmd.proto` (numbers, cmd ids, masks) and
  `client_codes.toml`.
- `v73/`: `open-shen-proto-v73`, the 7.3 client, laid out as `v72/`.
