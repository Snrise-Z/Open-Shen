"""Name every oneof of the extracted base schema.

A oneof name is not in the binary's descriptors, only each field's oneof index. Sources, in order:
the server's own Rust (`<message_snake>::<OneofCamel>::<FieldCamel>` and the struct field), then
Starlight-Protocol's base and V73 files (a oneof whose members match), then a fallback.

Usage: <python> -I name_oneofs.py <descriptors.json> <workspace root> <starlight root> <out.json>
"""
import json
import os
import re
import sys

FALLBACK = "kind"


def camel(name):
    return "".join(part[:1].upper() + part[1:] for part in name.split("_") if part)


def snake(name):
    name = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name)
    name = re.sub(r"(?<=[A-Z])([A-Z][a-z])", r"_\1", name)
    return name.lower()


def oneof_groups(base):
    """`{(message, oneof index): [field names]}` in field order."""
    groups = {}
    for message in base["messages"]:
        for field in message["fields"]:
            if "oneof" in field:
                groups.setdefault((message["name"], field["oneof"]), []).append(field["name"])
    return groups


def starlight_oneofs(root):
    """`{message short name: [(oneof name, {member field names})]}` from every proto file."""
    found = {}
    message_re = re.compile(r"\bmessage\s+(\w+)\s*\{")
    oneof_re = re.compile(r"\boneof\s+(\w+)\s*\{([^}]*)\}", re.S)
    field_re = re.compile(r"(\w+)\s*=\s*\d+")
    for folder in ("Starlight.Protocol.Base", "Starlight.Protocol.V73"):
        directory = os.path.join(root, folder)
        for name in sorted(os.listdir(directory)):
            if not name.endswith(".proto"):
                continue
            text = open(os.path.join(directory, name), encoding="utf-8", errors="replace").read()
            for oneof in oneof_re.finditer(text):
                owners = message_re.findall(text[:oneof.start()])
                if not owners:
                    continue
                members = set(field_re.findall(oneof.group(2)))
                found.setdefault(owners[-1], []).append((oneof.group(1), members))
    return found


def rust_uses(root):
    """Every `<module>::<Type>[::<Variant>]` path, braced imports included, in the workspace."""
    paths = set()
    path_re = re.compile(r"\b([a-z][a-z0-9_]*)::([A-Z][A-Za-z0-9]*)(?:::([A-Z][A-Za-z0-9]*))?")
    group_re = re.compile(r"\b([a-z][a-z0-9_]*)::\{([^}]*)\}")
    for base, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if d not in (".git", "target", "node_modules")]
        for name in files:
            if name.endswith(".rs"):
                text = open(os.path.join(base, name), encoding="utf-8", errors="replace").read()
                paths.update(path_re.findall(text))
                for module, items in group_re.findall(text):
                    for item in re.findall(r"\b([A-Z][A-Za-z0-9]*)\b", items):
                        paths.add((module, item, ""))
    return sorted(paths)


def name_group(message, members, context):
    starlight, uses, nested, oneof_counts = context
    short = message.split(".")[-1]
    module = snake(short)
    variants = {camel(member) for member in members}
    for used_module, used_type, used_variant in uses:
        if used_module == module and used_variant in variants:
            return snake(used_type), "rust"

    # `use <module>::Detail;` then `Detail::X(..)`: the module's only non-nested type.
    if oneof_counts[message] == 1:
        imported = {t for m, t, _ in uses if m == module and t not in nested.get(message, set())}
        if len(imported) == 1:
            return snake(imported.pop()), "rust"

    for oneof_name, oneof_members in starlight.get(short, []):
        if oneof_members & set(members):
            return oneof_name, "starlight"
    return None, "fallback"


def nested_types(base):
    """`{message: {short names of the messages and enums nested in it}}`."""
    nested = {}
    for entry in base["messages"] + base["enums"]:
        parent, _, short = entry["name"].rpartition(".")
        if parent:
            nested.setdefault(parent, set()).add(short)
    return nested


def main():
    descriptors, workspace, starlight_root, out_path = sys.argv[1:5]
    base = json.load(open(descriptors, encoding="utf-8"))[0]
    groups = oneof_groups(base)
    starlight = starlight_oneofs(starlight_root)
    uses = rust_uses(workspace)
    oneof_counts = {}
    for message, _ in groups:
        oneof_counts[message] = oneof_counts.get(message, 0) + 1
    context = (starlight, uses, nested_types(base), oneof_counts)
    names, sources = {}, {"rust": 0, "starlight": 0, "fallback": 0}
    for (message, index), members in sorted(groups.items()):
        name, source = name_group(message, members, context)
        sources[source] += 1
        taken = {n for (m, _), n in names.items() if m == message}
        if name is None or name in taken:
            name = FALLBACK if FALLBACK not in taken else "%s_%d" % (FALLBACK, index)
        names[(message, index)] = name
    out = [{"message": m, "oneof": i, "name": n, "members": groups[(m, i)]}
           for (m, i), n in sorted(names.items())]
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(out, handle, indent=1)
    print("oneofs:", len(groups), sources)


main()
