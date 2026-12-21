# Reproducing the server protocol

A normal `cargo build --locked -p open-shen` uses the schemas in `crates/open-shen-proto`.
No download, submodule or Python is required to build the server.

These tools reconstruct the **runtime schema** of the v0.1.6 Linux x86-64 release. They do not
recreate the private repository, its commit history, its older clients, or its original name maps
and build pipeline. A field absent from the release remains absent. Twelve unused oneof names
fall back to `kind`. File boundaries and some enum spellings are inferred. See
[plan 100](../../docs/agents/100_PROTO_RESTORE.md) for the layout and assumptions.

## Inputs

- `open-shen` from the [v0.1.6 release](https://github.com/KingRainbow44/Open-Shen/releases/tag/v0.1.6),
  `open-shen-linux-x86_64.tar.gz`, protocol pointer `043fb2c`.
  Binary SHA-256: `33c0eeb10109a98e4f71c3682d4318ad8e5de0ca74d9ba0ceb1c99b3cba3ddf7`.
- [Starlight-Protocol](https://github.com/capyb2222/Starlight-Protocol), the AGPL-3.0 fork of
  [kitkat-multiverse's protocol](https://gitlab.com/kitkat-multiverse/Starlight-Protocol), for
  names and file placement. Archive SHA-256:
  `b305257cfb19a3982e3bfac84eb2a370f0eaa2c61418e1e24884145d370dbf2a`.
- Python 3.10 or later with `pyelftools`. The scripts read the binary as data, never execute it.

## Regenerate into a scratch directory

Run from the repository root with `BIN` and `STARLIGHT` set to the absolute paths of the
executable and the source directory containing `Starlight.Protocol.Base` and `Starlight.Protocol.V73`.
Keep both inputs outside the checkout. Compare against the recovery commit, not the working
branch: later protocol corrections, including `PlayerLoginRsp.client_md5` and `client_silence_md5`
for 7.3, are not in the release. Review and preserve those changes when updating the schemas.

```bash
set -eu
OUT=$(mktemp -d)
TOOLS=tools/proto-restore
python3 -IB "$TOOLS/extract_descriptors.py" "$BIN" "$OUT/descriptors.json" GetPlayerTokenReq client_rand_key
python3 -IB "$TOOLS/extract_cmd_tables.py" "$BIN" "$OUT/descriptors.json" "$OUT/cmd_tables.json" \
    v72=743:24604,742:9233,744:27808,741:533 \
    v73=743:9973,742:25603,744:5855,741:9386
python3 -IB "$TOOLS/extract_client_codes.py" "$BIN" "$OUT/client_codes.json" activity_type v73=0 v72=1
python3 -IB "$TOOLS/name_oneofs.py" "$OUT/descriptors.json" . "$STARLIGHT" "$OUT/oneofs.json"
python3 -IB "$TOOLS/assign_files.py" "$OUT/descriptors.json" "$STARLIGHT" "$OUT/files.json"
python3 -IB "$TOOLS/emit_protos.py" "$OUT/descriptors.json" "$OUT/cmd_tables.json" "$OUT/oneofs.json" \
    "$OUT/client_codes.json" "$OUT/files.json" "$STARLIGHT" "$OUT/proto"
for file in "$OUT"/proto/{protocol.toml,base/proto/*.proto,v*/client_codes.toml,v*/proto/*.proto}; do
    git show "deb06b4e0:crates/open-shen-proto/${file#"$OUT/proto/"}" > "$OUT/release-file"
    diff -u "$OUT/release-file" "$file"
done
cargo test --locked -p open-shen-proto-base -p open-shen-proto
```

The three tables are base, v72 and v73 in this build. Expect 4,283 messages and 288 enums in
each, 1,884 and 1,680 nonzero command numbers respectively, and 152 and 157 client codes.
The two code tables run in the opposite order. A compiler or release change can alter the layout,
table order and anchors. Recheck them before using this on another build. Do not overwrite
`schema.lock`: its retired command IDs 1736 and 1737 do not appear in the binary.

`assign_files.py` uses the Starlight file names, explicit mappings for newer families and
references between messages. It moves non-command types into `define_base.proto` if their
imports would form a cycle. It does not read the activity handler test to generate its input.
