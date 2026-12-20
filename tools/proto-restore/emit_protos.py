"""Write the protocol crate's `.proto` files, `protocol.toml` and `client_codes.toml`.

Inputs are the JSON files the extract scripts and `assign_files.py` wrote, and Starlight-Protocol's
checkout, used only for enum value spellings. Base types go in the `base/proto/` file
`files.json` names for their top-level type; each version gets one `vNN/proto/cmd.proto`.

Usage: <python> -I emit_protos.py <descriptors.json> <cmd_tables.json> <oneofs.json>
           <client_codes.json> <files.json> <starlight root> <crate dir>
"""
import json
import os
import re
import sys

PACKAGE = "open_shen.proto"
OPTIONS_IMPORT = "open_shen/options.proto"
SHARED_FILES = ["define.proto", "retcode.proto", "packet_head.proto"]
VERSION_FILE = "cmd.proto"
STANDALONE = {"QueryCurrRegionHttpRsp"}
# The compiler sorts by the original spelling before removing the marker in reflection.
BASE_SPELLINGS = {"UgcEntityBasicInfo": "_UgcEntityBasicInfo"}
# Reflection omits retired fields. Plan 009 records the old numbers before each type change.
RESERVED = {
    "AbilityAppliedModifier": "13",
    "AbilityAttachedModifier": "4",
    "AbilityIdentifier": "3",
    "AbilityInvokeEntryHead": "5",
    "AbilityMixinRecoverInfo": "5",
    "GCGPickFinishNotify": "2",
    "GCGPickRoundInfo": "5",
    "GameplayRecommendationElementReliquarySetResponse": "1",
    "PlayerEnterSceneNotify": "5003 to 5006",
}
VERSIONS = [
    # name, set index in descriptors.json, client
    ("v72", 1, "7.2"),
    ("v73", 2, "7.3"),
]
FIRST_PACKETS = ["GetPlayerTokenReq"]
ENTITY_ID_SHIFT = 27
ENTITY_INDEX_BITS = 27
CLIENT_ENTITY_MARK = "0x7E00000"
CODES_READ = "restored from the v0.1.6 release binary"
INDENT = "  "
RUST_SPECIAL = {"self", "super", "crate", "Self"}


# Naming, as the compiler's `names.rs` computes it with heck 0.5.

def heck_words(text):
    """The words heck 0.5's `transform` splits `text` into."""
    words = []
    for chunk in re.split(r"[^0-9A-Za-z]", text):
        start, mode = 0, "boundary"
        for index, char in enumerate(chunk):
            if index + 1 == len(chunk):
                words.append(chunk[start:])
                break
            following = chunk[index + 1]
            next_mode = "lower" if char.islower() else "upper" if char.isupper() else mode
            if next_mode == "lower" and following.isupper():
                words.append(chunk[start:index + 1])
                start, mode = index + 1, "boundary"
            elif mode == "upper" and char.isupper() and following.islower():
                words.append(chunk[start:index])
                start, mode = index, "boundary"
            else:
                mode = next_mode
    return [word for word in words if word]


def shouty(text):
    return "_".join(word.upper() for word in heck_words(text))


def enum_constant(enum_short, value_name):
    """The Rust constant name of `value_name`, `r#` trimmed as the descriptors keep it."""
    prefix = shouty(enum_short) + "_"
    stripped = value_name
    if value_name.startswith(prefix):
        rest = value_name[len(prefix):]
        if rest[:1].isalpha() or rest[:1] == "_":
            stripped = rest
    if stripped in RUST_SPECIAL:
        return stripped + "_"
    return stripped


# The extracted schema.

class Schema:
    def __init__(self, descriptor_set, oneof_names, files):
        self.messages = descriptor_set["messages"]
        self.enums = descriptor_set["enums"]
        self.message_index = {m["name"]: i for i, m in enumerate(self.messages)}
        self.oneof_names = oneof_names
        self.files = files
        self.children = {}
        for kind, entries in (("message", self.messages), ("enum", self.enums)):
            for index, entry in enumerate(entries):
                parent = entry["name"].rpartition(".")[0]
                self.children.setdefault(parent, []).append((kind, index))

    def message(self, index):
        return self.messages[index]

    def top(self, dotted):
        return dotted.split(".")[0]

    def is_shared_message(self, index):
        return bool(self.messages[index].get("shared"))

    def is_shared_enum(self, index):
        """Top-level enums are shared; a nested one follows its top-level message."""
        name = self.enums[index]["name"]
        if "." not in name:
            return True
        return bool(self.messages[self.message_index[self.top(name)]].get("shared"))

    def base_file(self, dotted):
        return self.files[self.top(dotted)]


# Enum value spellings.

def starlight_values(root):
    """`{enum short name: {number: [value names]}}` from Starlight's base files."""
    found = {}
    enum_re = re.compile(r"\benum\s+(\w+)\s*\{([^}]*)\}", re.S)
    value_re = re.compile(r"^\s*(\w+)\s*=\s*(-?\d+)", re.M)
    directory = os.path.join(root, "Starlight.Protocol.Base")
    for name in sorted(os.listdir(directory)):
        if name.endswith(".proto"):
            text = open(os.path.join(directory, name), encoding="utf-8", errors="replace").read()
            for match in enum_re.finditer(text):
                numbers = found.setdefault(match.group(1), {})
                for value, number in value_re.findall(match.group(2)):
                    numbers.setdefault(int(number), []).append(value)
    return found


class EnumSpeller:
    """Picks a proto spelling per value that maps back to the extracted Rust name."""

    def __init__(self, starlight):
        self.starlight = starlight
        self.taken = set()

    def spell(self, enum, number, rust_name):
        short = enum["name"].split(".")[-1]
        scope = enum["name"].rpartition(".")[0]
        candidates = list(self.starlight.get(short, {}).get(number, []))
        candidates.append(shouty(short) + "_" + rust_name)
        if rust_name.endswith("_") and rust_name[:-1] in RUST_SPECIAL:
            candidates.append(shouty(short) + "_" + rust_name[:-1])
        for candidate in candidates:
            key = (scope, candidate)
            if enum_constant(short, candidate) == rust_name and key not in self.taken:
                self.taken.add(key)
                return candidate
        raise SystemExit("no spelling of %s.%s maps back to it" % (enum["name"], rust_name))


# Writing.

class Writer:
    def __init__(self):
        self.lines = []
        self.depth = 0

    def line(self, text=""):
        self.lines.append(INDENT * self.depth + text if text else "")

    def open(self, text):
        self.line(text + " {")
        self.depth += 1

    def close(self):
        self.depth -= 1
        self.line("}")

    def text(self):
        return "\n".join(self.lines) + "\n"


def scalar_or_type(field, type_name):
    if field["kind"] == "message":
        return type_name("message", field["ref"])
    if field["kind"] == "enum":
        return type_name("enum", field["ref"])
    return field["kind"]


def field_line(field, type_text, options, in_oneof):
    if field["rule"] == "map":
        key, name, number = field["map_key"], field["name"], field["number"]
        declaration = "map<%s, %s> %s = %d" % (key, type_text, name, number)
    else:
        label = ""
        if not in_oneof and field["rule"] in ("optional", "repeated"):
            label = field["rule"] + " "
        declaration = "%s%s %s = %d" % (label, type_text, field["name"], field["number"])
    if options:
        declaration += " [%s]" % ", ".join(options)
    return declaration + ";"


def base_field_options(field, message):
    options = []
    if field.get("entity_id"):
        options.append("(open_shen.entity_id) = true")
    for alt in field.get("alts", []):
        options.append('(open_shen.alts) = "%s"' % alt)
    if "payload" in field:
        selector = message["fields"][field["payload"]["selector"]]["name"]
        options.append('(open_shen.payload_by) = "%s"' % selector)
    return options


def mask_expression(steps):
    operators = {"add": "+", "sub": "-", "xor": "^"}
    expression = "value"
    for operation, operand in steps:
        expression = "(%s %s %d)" % (expression, operators[operation], operand)
    return expression[1:-1] if expression.startswith("(") else expression


def write_fields(writer, schema, message_index, fields, render):
    """Fields in order, each oneof as one block at its first member's place."""
    message = schema.message(message_index)
    done = set()
    for field in fields:
        oneof = field.get("oneof")
        if oneof is None:
            writer.line(render(field, False))
            continue
        if oneof in done:
            continue
        done.add(oneof)
        writer.open("oneof %s" % schema.oneof_names[(message["name"], oneof)])
        for member in fields:
            if member.get("oneof") == oneof:
                writer.line(render(member, True))
        writer.close()


def write_enum(writer, enum, speller, payloads):
    numbers = [number for number, _ in enum["values"]]
    writer.open("enum %s" % enum["name"].split(".")[-1])
    if len(set(numbers)) != len(numbers):
        writer.line("option allow_alias = true;")
    values = sorted(enum["values"], key=lambda value: value[0] != 0)
    for number, rust_name in values:
        spelled = speller.spell(enum, number, rust_name)
        payload = payloads.get(number)
        option = ' [(open_shen.payload) = "%s"]' % payload if payload else ""
        writer.line("%s = %d%s;" % (spelled, number, option))
    writer.close()


# Base files.

class BaseEmitter:
    def __init__(self, schema, speller):
        self.schema = schema
        self.speller = speller
        self.payloads = self.enum_payloads()

    def enum_payloads(self):
        """`{enum index: {value number: payload message name}}` from every payload field."""
        payloads = {}
        for message in self.schema.messages:
            for field in message["fields"]:
                if "payload" not in field:
                    continue
                selector = message["fields"][field["payload"]["selector"]]
                table = payloads.setdefault(selector["ref"], {})
                for value, message_index in field["payload"]["messages"]:
                    table[value] = self.schema.message(message_index)["name"]
        return payloads

    def type_name(self, kind, index):
        entries = self.schema.messages if kind == "message" else self.schema.enums
        name = entries[index]["name"]
        return ".%s.%s" % (PACKAGE, BASE_SPELLINGS.get(name, name))

    def write_message(self, writer, index):
        message = self.schema.message(index)
        name = message["name"]
        writer.open("message %s" % BASE_SPELLINGS.get(name, name).split(".")[-1])
        if "command" in message:
            writer.line("option (open_shen.command) = %d;" % message["command"])
        if message["name"] in STANDALONE:
            writer.line("option (open_shen.standalone) = true;")
        if message["name"] in RESERVED:
            writer.line("reserved %s;" % RESERVED[message["name"]])
        self.write_children(writer, message["name"])

        def render(field, in_oneof):
            type_text = scalar_or_type(field, self.type_name)
            return field_line(field, type_text, base_field_options(field, message), in_oneof)

        write_fields(writer, self.schema, index, message["fields"], render)
        writer.close()

    def write_children(self, writer, parent):
        for kind, index in self.schema.children.get(parent, []):
            if kind == "enum":
                write_enum(writer, self.schema.enums[index], self.speller,
                           self.payloads.get(index, {}))
            else:
                self.write_message(writer, index)

    def files(self):
        writers, references = {}, {}
        for kind, index in self.schema.children.get("", []):
            entries = self.schema.messages if kind == "message" else self.schema.enums
            writer = writers.setdefault(self.schema.base_file(entries[index]["name"]), Writer())
            if kind == "enum":
                write_enum(writer, entries[index], self.speller, self.payloads.get(index, {}))
            else:
                self.write_message(writer, index)
            writer.line()
        for file_name, writer in writers.items():
            body = writer.text()
            references[file_name] = self.imports_of(body, file_name)
        check_acyclic(references)
        return {name: header(PACKAGE, references[name], writers[name].text()) for name in writers}

    def imports_of(self, body, own_file):
        imports = set()
        for dotted in re.findall(r"\.open_shen\.proto\.([A-Za-z0-9_.]+)", body):
            target = self.schema.base_file(dotted.removeprefix("_"))
            if target != own_file:
                imports.add(target)
        if "(open_shen." in body:
            imports.add(OPTIONS_IMPORT)
        return sorted(imports)


def check_acyclic(references):
    state = {}

    def visit(name, path):
        if state.get(name) == "done":
            return
        if state.get(name) == "open":
            raise SystemExit("import cycle: %s" % " -> ".join(path + [name]))
        state[name] = "open"
        for target in references.get(name, []):
            visit(target, path + [name])
        state[name] = "done"

    for name in references:
        visit(name, [])


def header(package, imports, body):
    lines = ['syntax = "proto3";', "package %s;" % package, ""]
    lines += ['import "%s";' % name for name in imports]
    if imports:
        lines.append("")
    return "\n".join(lines) + "\n" + body.rstrip("\n") + "\n"


# Version files.

class VersionEmitter:
    def __init__(self, schema, version_set, cmd_table, version_name, speller):
        self.schema = schema
        self.version = version_set
        self.cmd_by_kind = {int(kind): cmd for kind, cmd in cmd_table.items()}
        self.package = "%s.%s" % (PACKAGE, version_name)
        self.speller = speller
        self.defined = self.messages_to_define()

    def present_fields(self, index):
        return [field for field in self.version["messages"][index]["fields"] if field["number"]]

    def messages_to_define(self):
        present = set()
        for index, message in enumerate(self.schema.messages):
            if self.schema.is_shared_message(index):
                continue
            if message.get("command") in self.cmd_by_kind or self.present_fields(index):
                present.add(index)
        pending = list(present)
        while pending:
            index = pending.pop()
            for referred in self.referred_messages(index):
                if referred not in present and not self.schema.is_shared_message(referred):
                    present.add(referred)
                    pending.append(referred)
        return self.with_containers(present)

    def referred_messages(self, index):
        for field in self.present_fields(index):
            if field["kind"] == "message":
                yield field["ref"]
            if field["kind"] == "enum":
                parent = self.schema.enums[field["ref"]]["name"].rpartition(".")[0]
                if parent:
                    yield self.schema.message_index[parent]
            for _, message_index in field.get("payload", {}).get("messages", []):
                yield message_index

    def with_containers(self, present):
        """Present messages plus every message one of them is nested in."""
        defined = set(present)
        for index in present:
            name = self.schema.message(index)["name"]
            while "." in name:
                name = name.rpartition(".")[0]
                defined.add(self.schema.message_index[name])
        return defined

    def type_name(self, kind, index):
        if kind == "message":
            name = self.schema.message(index)["name"]
            shared = self.schema.is_shared_message(index)
        else:
            name = self.schema.enums[index]["name"]
            shared = self.schema.is_shared_enum(index)
        return ".%s.%s" % (PACKAGE if shared else self.package, name)

    def write_message(self, writer, index):
        message = self.schema.message(index)
        writer.open("message %s" % message["name"].split(".")[-1])
        cmd = self.cmd_by_kind.get(message.get("command"))
        if cmd:
            writer.line("option (open_shen.cmd_id) = %d;" % cmd)
        for kind, child in self.schema.children.get(message["name"], []):
            if kind == "enum":
                write_enum(writer, self.schema.enums[child], self.speller, {})
            elif child in self.defined:
                self.write_message(writer, child)

        def render(field, in_oneof):
            type_text = scalar_or_type(field, self.type_name)
            options = []
            if "mask" in field:
                options.append('(open_shen.mask) = "%s"' % mask_expression(field["mask"]))
            return field_line(field, type_text, options, in_oneof)

        write_fields(writer, self.schema, index, self.present_fields(index), render)
        writer.close()

    def file(self):
        writer = Writer()
        for kind, index in self.schema.children.get("", []):
            if kind == "message" and index in self.defined:
                self.write_message(writer, index)
                writer.line()
        body = writer.text()
        imports = {OPTIONS_IMPORT}
        for dotted in re.findall(r"\.open_shen\.proto\.(?!v\d+\.)([A-Za-z0-9_.]+)", body):
            imports.add(self.schema.base_file(dotted))
        return header(self.package, sorted(imports), body)


# Manifest and client codes.

def manifest():
    lines = [
        "format = 1",
        'crate_prefix = "open_shen_proto"',
        "",
        "[base]",
        'dir = "base/proto"',
        "shared = [%s]" % ", ".join('"%s"' % name for name in SHARED_FILES),
    ]
    for name, _, client in VERSIONS:
        lines += [
            "",
            "[[version]]",
            'name = "%s"' % name,
            'client = "%s"' % client,
            "first_packets = [%s]" % ", ".join('"%s"' % p for p in FIRST_PACKETS),
            "entity_id_shift = %d" % ENTITY_ID_SHIFT,
            "entity_index_bits = %d" % ENTITY_INDEX_BITS,
            "client_entity_mark = %s" % CLIENT_ENTITY_MARK,
        ]
    return "\n".join(lines) + "\n"


def client_codes_file(codes):
    lines = []
    for code in codes:
        lines += [
            "[[code]]",
            'family = "%s"' % code["family"],
            'name = "%s"' % code["name"],
            "code = %d" % code["code"],
            'read = "%s"' % CODES_READ,
            "",
        ]
    return "\n".join(lines)


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)


def main():
    arguments = sys.argv[1:8]
    descriptors_path, tables_path, oneofs_path, codes_path, files_path = arguments[:5]
    starlight_root, crate = arguments[5:]
    sets = json.load(open(descriptors_path, encoding="utf-8"))
    tables = json.load(open(tables_path, encoding="utf-8"))
    oneof_names = {(o["message"], o["oneof"]): o["name"]
                   for o in json.load(open(oneofs_path, encoding="utf-8"))}
    codes = json.load(open(codes_path, encoding="utf-8"))
    files = json.load(open(files_path, encoding="utf-8"))
    schema = Schema(sets[0], oneof_names, files)
    spellings = starlight_values(starlight_root)

    for name, text in BaseEmitter(schema, EnumSpeller(spellings)).files().items():
        write(os.path.join(crate, "base", "proto", name), text)
    for name, set_index, _ in VERSIONS:
        speller = EnumSpeller(spellings)
        emitter = VersionEmitter(schema, sets[set_index], tables[name], name, speller)
        write(os.path.join(crate, name, "proto", VERSION_FILE), emitter.file())
        write(os.path.join(crate, name, "client_codes.toml"), client_codes_file(codes[name]))
        print("%s: %d messages" % (name, len(emitter.defined)))
    write(os.path.join(crate, "protocol.toml"), manifest())
    print("base: %d messages, %d enums" % (len(schema.messages), len(schema.enums)))


main()
