"""Export each version's `client_codes` table: arrays of `ClientCode { family, name, code }`.

A record is 40 bytes: family `&str` at +0/+8, name `&str` at +16/+24, code `u32` at +32. The
version tables sit back to back, each sorted by family then code, so one walk over well formed
records is cut wherever that order restarts. Which run is which version is given on the command
line: the run holding the 7.3-only activity codes (7301 to 7304) is `v73`.

Usage: <python> -I extract_client_codes.py <elf> <out.json> <a family name> <version>=<run> ...
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from elfmap import ElfMap  # noqa: E402

RECORD = 40
MAX_TEXT = 64


def record_at(elf, address):
    """The record at `address`, or None when it is not a well formed `ClientCode`."""
    try:
        if not (elf.is_ptr(address) and elf.is_ptr(address + 16)):
            return None
        family_length, name_length = elf.u64(address + 8), elf.u64(address + 24)
        if not (0 < family_length <= MAX_TEXT and 0 < name_length <= MAX_TEXT):
            return None
        family = elf.text(elf.ptr(address), family_length)
        name = elf.text(elf.ptr(address + 16), name_length)
    except (UnicodeDecodeError, TypeError):
        return None
    if not (family.replace("_", "").isalnum() and family.islower()):
        return None
    return {"family": family, "name": name, "code": elf.u32(address + 32)}


def walk_around(elf, address):
    start = address
    while record_at(elf, start - RECORD):
        start -= RECORD
    end = address
    while record_at(elf, end):
        end += RECORD
    return [record_at(elf, a) for a in range(start, end, RECORD)]


def sorted_runs(records):
    runs = [[]]
    for record in records:
        key = (record["family"], record["code"])
        if runs[-1] and key < (runs[-1][-1]["family"], runs[-1][-1]["code"]):
            runs.append([])
        runs[-1].append(record)
    return runs


def first_walk(elf, family):
    needle = family.encode()
    position = 0
    while True:
        index = elf.data.find(needle, position)
        if index < 0:
            raise SystemExit("no client code table names %s" % family)
        position = index + 1
        for slot in elf.by_target.get(elf.address(index), []):
            if elf.u64(slot + 8) == len(needle) and record_at(elf, slot):
                return walk_around(elf, slot)


def main():
    elf_path, out_path, family = sys.argv[1:4]
    labels = dict(argument.split("=") for argument in sys.argv[4:])
    elf = ElfMap(elf_path)
    runs = sorted_runs(first_walk(elf, family))
    print("runs:", [len(run) for run in runs])
    out = {version: runs[int(run)] for version, run in labels.items()}
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(out, handle, indent=1, sort_keys=True)


main()
