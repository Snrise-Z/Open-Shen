"""Choose the base `.proto` file of every top-level type of the extracted schema.

The binary keeps no file names, but the workspace's tests read two base files by path, so the
split follows upstream where anything says how:
- `PacketHead`, `Retcode`, the region bodies and every shared message and top-level enum go to
  the shared or dispatch files plan 008 names.
- The post-Starlight activity families are explicit. The handler coverage test must be able to
  detect a missing registration independently of the schema.
- Any other message keeps its Starlight-Protocol file; a base message Starlight kept in
  `define.proto` goes to `define_base.proto`.
- A message Starlight lacks follows its Req/Rsp/Notify sibling, then the first message that
  names it, then the Starlight message sharing the longest name prefix, else `cmd_misc.proto`.

Usage: python3 -I assign_files.py <descriptors.json> <starlight root> <out.json>
"""
import json
import os
import re
import sys

DEFINE, DEFINE_BASE, DISPATCH = "define.proto", "define_base.proto", "dispatch.proto"
ACTIVITY, MISC, UGC = "cmd_activity.proto", "cmd_misc.proto", "cmd_ugc.proto"
FIXED = {
    "PacketHead": "packet_head.proto",
    "Retcode": "retcode.proto",
    "QueryCurrRegionHttpRsp": DISPATCH,
    "RegionInfo": DISPATCH,
}
NEW_PAIRS = {
    "AdventurerStatueEditStatueCombination": MISC,
    "CheckArenaChallengeLevel": ACTIVITY,
    "EnterArenaChallengeLevel": ACTIVITY,
    "GCGAutoBattleCardChoose": "cmd_gcg.proto",
    "GCGPVEInfiniteStartGame": "cmd_gcg.proto",
    "GCGPVEPuzzleStartGame": "cmd_gcg.proto",
    "GetActivityPreviewAvatarInfo": ACTIVITY,
    "GetRecommendedMusicGameBook": ACTIVITY,
    "LanV6CardSetFavorite": UGC,
    "UseTreasureKey": ACTIVITY,
    "WeekActiveGetReward": MISC,
    "WeekActiveSelectAvatar": MISC,
}
ACTIVITY_FAMILIES = ("ActivityClientPlay", "LeyLineChallenge", "MonsterChessV2", "MusicGameBook")
SUFFIXES = ("Req", "Rsp", "Notify")


def starlight_files(root):
    """`{top-level type name: file}` from Starlight's base directory."""
    files = {}
    directory = os.path.join(root, "Starlight.Protocol.Base")
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".proto"):
            continue
        depth = 0
        for line in open(os.path.join(directory, name), encoding="utf-8", errors="replace"):
            match = re.match(r"\s*(message|enum)\s+(\w+)", line)
            if match and depth == 0:
                files[match.group(2)] = name
            depth += line.count("{") - line.count("}")
    return files


def stem(name):
    for suffix in SUFFIXES:
        if name.endswith(suffix):
            return name[: -len(suffix)]
    return name


def words(name):
    return re.findall(r"[A-Z][a-z0-9]*|[a-z0-9]+", name)


class Assigner:
    def __init__(self, base, starlight):
        self.messages = base["messages"]
        self.enums = base["enums"]
        self.starlight = starlight
        self.files = {}

    def fixed_file(self, message):
        name = message["name"]
        if name in FIXED:
            return FIXED[name]
        if message.get("shared"):
            return DEFINE
        if name in self.starlight:
            original = self.starlight[name]
            return DEFINE_BASE if original == DEFINE else original
        if name.endswith(("Req", "Rsp")):
            if name.startswith(ACTIVITY_FAMILIES):
                return ACTIVITY
            return NEW_PAIRS.get(stem(name))
        return None

    def run(self):
        for enum in self.enums:
            if "." not in enum["name"]:
                self.files[enum["name"]] = FIXED.get(enum["name"], DEFINE)
        tops = [m for m in self.messages if "." not in m["name"]]
        pending = []
        for message in tops:
            chosen = self.fixed_file(message)
            if chosen:
                self.files[message["name"]] = chosen
            else:
                pending.append(message["name"])
        for name in pending:
            self.files[name] = self.sibling_file(name)
        for name in pending:
            if self.files[name] is None:
                self.files[name] = self.referrer_file(name) or self.prefix_file(name)
        return self.files

    def sibling_file(self, name):
        for suffix in SUFFIXES:
            sibling = self.files.get(stem(name) + suffix)
            if sibling and sibling != DEFINE:
                return sibling
        return None

    def referrer_file(self, name):
        index = next(i for i, m in enumerate(self.messages) if m["name"] == name)
        for message in self.messages:
            refers = any(f["kind"] == "message" and f.get("ref") == index for f in message["fields"])
            chosen = self.files.get(message["name"].split(".")[0])
            if refers and chosen and chosen != DEFINE:
                return chosen
        return None

    def prefix_file(self, name):
        own = words(name)
        best, best_length = MISC, 1
        for other, chosen in self.starlight.items():
            if not chosen.startswith("cmd_"):
                continue
            length = 0
            for mine, theirs in zip(own, words(other)):
                if mine != theirs:
                    break
                length += 1
            if length > best_length:
                best, best_length = chosen, length
        return best


def main():
    descriptors, starlight_root, out_path = sys.argv[1:4]
    base = json.load(open(descriptors, encoding="utf-8"))[0]
    assigner = Assigner(base, starlight_files(starlight_root))
    files = assigner.run()
    moved = CycleBreaker(base, files).run()
    print("moved to %s to break import cycles: %d" % (DEFINE_BASE, moved))
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(files, handle, indent=1, sort_keys=True)
    counts = {}
    for chosen in files.values():
        counts[chosen] = counts.get(chosen, 0) + 1
    print(len(files), "types in", len(counts), "files")


class CycleBreaker:
    """Moves non-command messages to `define_base.proto` until no two base files import each other.

    Only the messages a cycle runs through move, with the base messages they name in turn, so the
    rest keeps the file chosen above.
    """

    LOW = {DEFINE, DEFINE_BASE, "retcode.proto", "packet_head.proto"}

    def __init__(self, base, files):
        self.files = files
        self.commands = {m["name"] for m in base["messages"] if "command" in m}
        self.depends = {}
        messages = base["messages"]
        for message in messages:
            top = message["name"].split(".")[0]
            targets = self.depends.setdefault(top, set())
            for field in message["fields"]:
                if field["kind"] == "message":
                    target = messages[field["ref"]]["name"].split(".")[0]
                    if target != top:
                        targets.add(target)

    def file_edges(self):
        """`{(from file, to file): [(from message, to message)]}` over every reference."""
        edges = {}
        for source, targets in self.depends.items():
            for target in targets:
                pair = (self.files[source], self.files[target])
                if pair[0] != pair[1]:
                    edges.setdefault(pair, []).append((source, target))
        return edges

    def find_cycle(self, edges):
        graph = {}
        for source, target in edges:
            graph.setdefault(source, set()).add(target)
        state = {}

        def visit(node, path):
            state[node] = "open"
            for following in sorted(graph.get(node, ())):
                if state.get(following) == "open":
                    return path[path.index(following):] + [node, following]
                if following not in state:
                    found = visit(following, path + [node])
                    if found:
                        return found
            state[node] = "done"
            return None

        for node in sorted(graph):
            if node not in state:
                found = visit(node, [])
                if found:
                    return found
        return None

    def move(self, name):
        if self.files[name] in self.LOW:
            return 0
        if name in self.commands:
            raise SystemExit("command %s would have to leave %s" % (name, self.files[name]))
        self.files[name] = DEFINE_BASE
        return 1 + sum(self.move(target) for target in sorted(self.depends.get(name, ())))

    def run(self):
        moved = 0
        while True:
            edges = self.file_edges()
            cycle = self.find_cycle(edges)
            if cycle is None:
                return moved
            progress = 0
            for step in zip(cycle, cycle[1:]):
                if step[1] in self.LOW:
                    continue
                for _, target in edges[step]:
                    progress += self.move(target)
                if progress:
                    break
            if not progress:
                raise SystemExit("import cycle with nothing to move: %s" % " -> ".join(cycle))
            moved += progress


main()
