"""Export each version's `MessageKind -> CmdId` table, a `u16` array indexed by base command id.

The table is found from a few known `kind:cmd` anchors of that version; an entry of 0 means the
version has no such command and is left out.

Usage: <python> -I extract_cmd_tables.py <elf> <descriptors.json> <out.json>
           <version>=<kind>:<cmd>,<kind>:<cmd>,... [...]
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from elfmap import ElfMap  # noqa: E402

ENTRY = 2


def find_table(data, anchors):
    """File offset of the entry for kind 1, where every anchor lines up; exactly one is expected."""
    first_kind, first_cmd = anchors[0]
    found = []
    needle = struct.pack("<H", first_cmd)
    position = 0
    while True:
        index = data.find(needle, position)
        if index < 0:
            break
        position = index + 1
        if index % ENTRY:
            continue
        start = index - ENTRY * (first_kind - 1)
        if all(read(data, start, kind) == cmd for kind, cmd in anchors):
            found.append(start)
    if len(found) != 1:
        raise SystemExit("anchors %s match %d tables, expected one" % (anchors, len(found)))
    return found[0]


def read(data, start, kind):
    at = start + ENTRY * (kind - 1)
    if at < 0 or at + ENTRY > len(data):
        return None
    return struct.unpack_from("<H", data, at)[0]


def parse_anchors(text):
    name, _, pairs = text.partition("=")
    anchors = [tuple(int(part) for part in pair.split(":")) for pair in pairs.split(",")]
    return name, anchors


def main():
    elf_path, descriptors_path, out_path = sys.argv[1:4]
    elf = ElfMap(elf_path)
    base = json.load(open(descriptors_path, encoding="utf-8"))[0]
    kinds = sorted(message["command"] for message in base["messages"] if "command" in message)
    tables = {}
    for argument in sys.argv[4:]:
        name, anchors = parse_anchors(argument)
        start = find_table(elf.data, anchors)
        table = {}
        for kind in kinds:
            cmd = read(elf.data, start, kind)
            if cmd:
                table[str(kind)] = cmd
        if len(set(table.values())) != len(table):
            raise SystemExit("%s: a cmd id repeats, so the table is not this one" % name)
        tables[name] = table
        print("%s: table at %#x, %d of %d kinds have a cmd id"
              % (name, start, len(table), len(kinds)))
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(tables, handle, indent=1, sort_keys=True)


main()
