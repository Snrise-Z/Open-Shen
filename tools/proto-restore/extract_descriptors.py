"""Export every `DescriptorSet` static of an Open Shen release binary as JSON.

Layouts were read off the binary against known messages (see the plan file 100):
- `DescriptorSet`: messages `Cow<[MessageDescriptor]>`, enums `Cow<[EnumDescriptor]>`, 48 bytes.
- `MessageDescriptor`, 56 bytes: name at +8/+16, fields at +32/+40, command `Option<u16>` at
  +48/+50, shared at +52.
- `FieldDescriptor`, 128 bytes: name +8/+16, alts +32/+40, payload niche +48 (`...fe` is None),
  payload table +56/+64, payload selector +72, kind tag +80 and index +84, rule +88, mask +96/+104,
  oneof `Option<u16>` +112/+114, number +116, entity id +120.
- `EnumDescriptor`, 48 bytes: name +8/+16, values +32/+40; a value is 32 bytes, number +0,
  name +16/+24.

Usage: <python> -I extract_descriptors.py <elf> <out.json> <anchor message> <anchor field>
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from elfmap import ElfMap  # noqa: E402

MESSAGE_RECORD = 56
FIELD_RECORD = 128
ENUM_RECORD = 48
ENUM_VALUE_RECORD = 32
ALT_RECORD = 24
PAYLOAD_ENTRY = 8
MASK_STEP = 16
NONE_NICHE = 0xFFFFFFFFFFFFFFFE
MAX_FIELDS = 400

KINDS = [
    "double", "float", "int32", "int64", "uint32", "uint64", "sint32", "sint64", "fixed32",
    "fixed64", "sfixed32", "sfixed64", "bool", "string", "bytes", "enum", "message",
]
KIND_ENUM = 15
KIND_MESSAGE = 16
RULE_IMPLICIT = 17
RULE_OPTIONAL = 18
RULE_REPEATED = 19
MASK_OPS = ["add", "sub", "xor"]


def cow_str(elf, address):
    return elf.text(elf.ptr(address + 8), elf.u64(address + 16))


def slice_of(elf, address):
    """`(pointer, length)` of the `Cow<[T]>` at `address`."""
    return elf.ptr(address + 8), elf.u64(address + 16)


def kind_of(elf, address):
    tag = elf.u32(address)
    index = elf.u32(address + 4)
    entry = {"kind": KINDS[tag]}
    if tag in (KIND_ENUM, KIND_MESSAGE):
        entry["ref"] = index
    return entry


def rule_of(elf, address):
    tag = elf.u32(address)
    if tag == RULE_IMPLICIT:
        return {"rule": "implicit"}
    if tag == RULE_OPTIONAL:
        return {"rule": "optional"}
    if tag == RULE_REPEATED:
        return {"rule": "repeated"}
    return {"rule": "map", "map_key": KINDS[tag]}


def mask_of(elf, address):
    pointer, length = elf.ptr(address), elf.u64(address + 8)
    if pointer == 0:
        return None
    steps = []
    for index in range(length):
        step = pointer + MASK_STEP * index
        steps.append([MASK_OPS[elf.u64(step)], elf.u64(step + 8)])
    return steps


def payload_of(elf, record):
    if elf.u64(record + 48) == NONE_NICHE:
        return None
    pointer, length = elf.ptr(record + 56), elf.u64(record + 64)
    entries = []
    for index in range(length):
        entry = pointer + PAYLOAD_ENTRY * index
        entries.append([elf.i32(entry), elf.u32(entry + 4)])
    return {"selector": elf.u16(record + 72), "messages": entries}


def field_of(elf, record):
    alts_pointer, alts_length = slice_of(elf, record + 24)
    field = {
        "name": cow_str(elf, record),
        "number": elf.u32(record + 116),
        **kind_of(elf, record + 80),
        **rule_of(elf, record + 88),
    }
    if alts_length:
        field["alts"] = [cow_str(elf, alts_pointer + ALT_RECORD * i) for i in range(alts_length)]
    if elf.u16(record + 112):
        field["oneof"] = elf.u16(record + 114)
    mask = mask_of(elf, record + 96)
    if mask:
        field["mask"] = mask
    if elf.u8(record + 120):
        field["entity_id"] = True
    payload = payload_of(elf, record)
    if payload:
        field["payload"] = payload
    return field


def message_of(elf, record):
    fields_pointer, count = slice_of(elf, record + 24)
    message = {"name": cow_str(elf, record), "fields": []}
    if elf.u16(record + 48):
        message["command"] = elf.u16(record + 50)
    if elf.u8(record + 52):
        message["shared"] = True
    for index in range(count):
        message["fields"].append(field_of(elf, fields_pointer + FIELD_RECORD * index))
    return message


def enum_of(elf, record):
    values_pointer, count = slice_of(elf, record + 24)
    values = []
    for index in range(count):
        value = values_pointer + ENUM_VALUE_RECORD * index
        values.append([elf.i32(value), cow_str(elf, value + 8)])
    return {"name": cow_str(elf, record), "values": values}


def anchor_records(elf, message_name, field_name):
    """Message records named `message_name` that hold a field named `field_name`."""
    needle = message_name.encode()
    found = []
    start = 0
    while True:
        index = elf.data.find(needle, start)
        if index < 0:
            return found
        start = index + 1
        for slot in elf.by_target.get(elf.address(index), []):
            if elf.u64(slot + 8) != len(needle):
                continue
            record = slot - 8
            fields_pointer, count = slice_of(elf, record + 24)
            if not (elf.is_ptr(record + 32) and 0 < count <= MAX_FIELDS):
                continue
            names = [cow_str(elf, fields_pointer + FIELD_RECORD * i) for i in range(count)]
            if field_name in names:
                found.append(record)


def set_holding(elf, record):
    """The `DescriptorSet` address whose message slice contains `record`."""
    best = None
    for index in range(0, 20000):
        start = record - MESSAGE_RECORD * index
        for holder in elf.by_target.get(start, []):
            count = elf.u64(holder + 8)
            if count > index and (best is None or count > best[1]):
                best = (holder - 8, count)
    return best


def export_set(elf, address):
    messages_pointer, message_count = slice_of(elf, address)
    enums_pointer, enum_count = slice_of(elf, address + 24)
    return {
        "address": hex(address),
        "messages": [message_of(elf, messages_pointer + MESSAGE_RECORD * i)
                     for i in range(message_count)],
        "enums": [enum_of(elf, enums_pointer + ENUM_RECORD * i) for i in range(enum_count)],
    }


def main():
    elf_path, out_path, anchor_message, anchor_field = sys.argv[1:5]
    elf = ElfMap(elf_path)
    sets = []
    for record in anchor_records(elf, anchor_message, anchor_field):
        holding = set_holding(elf, record)
        if holding is None:
            print("no set holds %#x" % record)
            continue
        address, count = holding
        print("set %#x: %d messages (anchor %#x)" % (address, count, record))
        sets.append(export_set(elf, address))
    with open(out_path, "w", encoding="utf-8") as out:
        json.dump(sets, out, indent=1)
    for exported in sets:
        print(exported["address"], len(exported["messages"]), "messages", len(exported["enums"]),
              "enums")


main()
