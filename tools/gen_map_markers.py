#!/usr/bin/env python3
"""The map's markers: writes crates/eqoa/src/map/markers_data.rs.

Three kinds, each drawn on the map (M) at its place, the first two with a
tooltip:

  - EQOA-Data's XP camps (github.com/Jadiction/EQOA-Data, MIT: Map/zones.json's
    pois of category "camp", the 69 with a note being its XP-camp guide), the
    guide's camps (guide: true) and its other camps go-eqoa-server has (its
    internal/handlers/mapcamps.go, its gen_camp_teles.py --map-out: shown by the
    name it gives, in their zone; drawn under the guide's), the guide's being the
    49 go-eqoa-server places (its internal/handlers/camps.go, written by its
    tools/gen_camp_teles.py: each camp on one of its creatures' spawns, where
    the guide's map point was off on the creatures' cluster): the guide's name,
    level range and note, the rare and raid creatures EQOA-Data's map marks
    near it, and the notable items of its zone's biome loot table at its
    levels (EQOA-Data's items name their drop as one of thirteen biome tables;
    its zones list their quadrants' biomes), as go-eqoa-server's
    tools/seed_camp_loot.py binds the camp's creatures to it.
  - The coaches: each coachman at its spawn, the town go-eqoa-server's
    internal/entity/coachtowns.go names for it (its coachLocationNames) and the
    towns its coach runs to (EQOA-Data's Map/coach_map.json, in those names; a
    town only named as a destination runs to the towns naming it); and the
    routes as lines, each pair of towns the coach map joins once, both ends in
    one world (a coach's place, else the town's; Oggok's routes, out of Rathe
    into Tunaria, left out).
  - The towns: EQOA-Data's Map/zones.json towns, each in its world: Tunaria's
    where coachtowns.go's coachTowns puts it (the same points by its fit, in
    the names its coach menus use), Odus's by the camps' fit below, Oggok in
    Rathe (Frontiers' Tunaria has no zone where the sheet puts it, past its
    Oggok Gate; Coachman Dilga stands in Rathe's Oggok); two of a name told
    apart by their sides, as coachTowns tells Hazinak's. Each with its side
    and its size, the spawns within TOWN_REACH of it, the order its name gives
    way in when names crowd.

Every camp's levels are its creatures' on the server (the database's npc_level):
the lowest and highest of the names gen_camp_teles.py gives it (camps.go's
campNotes, mapcamps.go's Creatures) within its reach (CREATURE_REACH of its
anchor; a FAQ, census or hand-placed camp's own centre and reach; a camp the
FAQ re-levelled, its kinds in the FAQ's box; a lone boss above them all and a
lone weakling far under them left out), never the
guide's own range (Live petition 5675: the guide's siloths 45-50, the Salt
Mine's 39-41). Only a camp none of whose creatures stand there keeps the
guide's (said). --check-db <another shard's eqoa.db> says every camp whose
levels differ there.

Every camp's zone (place) is the one the game itself names there (its start
menu's: the zone of the grid cell the camp stands in, crates/eqoa/src/zones.rs,
in WORDS.TXT's words as the client spells them), never EQOA-Data's label for
it: 56 of the 455 camps were filed under a neighbour's (Live petition 7910:
Sunnyvale, in Jared's Blight by Darvar Manor, under Alseop's Wall). A zone's
name inside a camp's, spelled otherwise there, is spelled as the game does.

Where the rare creatures stand: EQOA-Data's map points laid over the game by a
fit of the camps' own points to where the camps are (Tunaria and Odus each
their own, printed with how close they come).

    python3 -E -s tools/gen_map_markers.py --server ../go-eqoa-server \\
        --eqoa-data ../external/EQOA-Data --db <a copy of go-eqoa-server's eqoa.db> \\
        [--check-db <the other shard's>] [--words <the disc's DATA/WORDS.TXT>] \\
        [--out crates/eqoa/src/map/markers_data.rs]

The database is read only, for the camps' levels and the coachmen's spawns (npcs). Without --out it
prints what it would write.
"""

import argparse
import collections
import difflib
import importlib.util
import json
import math
import os
import re
import sqlite3
import sys

# How far under every other creature of a camp a single one stands to be no part of the camp's levels.
LONE_GAP = 4
# The name players know a camp by, by its key: QuestMasters' camp guide has the Undead Village as "Sunnyvale Village"
# (Live petition 7910).
KNOWN_AS = {"undeadvillage": "Sunnyvale (Undead Village)"}
# Creatures of a camp its list on the server leaves out, for its levels.
ALSO_THERE = {"undeadvillage": ["enraged villager", "village guard", "village pet", "raised pet", "undead banker", "undead shopkeeper",
                                "Mari Hesper", "Jonathan Hesper", "Kieran Douglas", "Tristan Daren", "Jake Jenkins"]}
# How far from a camp a rare creature counts as the camp's, in game units, by
# world: Tunaria's fit comes within a few units, Odus's within a few hundred.
RARE_REACH = {0: 700.0, 2: 1500.0}
# A rare creature EQOA-Data's map marks near camps it never spawned at, and those
# camps' keys: Quintashi spawned in his lair, at none of these three (Live
# petitions 5738-5740, jibrish 2026-11-30).
NOT_RARE = {"Quintashi": {"kerranabyssmalseasouth", "hamadryadsabyssmalsea", "kerranpriestsabyssmalsea"}}
# The notable drops listed: the items of the camp's table at its levels
# (within this many of its range), the highest first.
DROPS = 4
DROP_SLACK = 2
# Where Odus is on EQOA-Data's sheet: the southwest (its camps' points all lie
# there, Tunaria's none).
def map_world(mx, my):
    return 2 if mx < 3700 and my > 7400 else 0


# Coachmen coachtowns.go's list names no town for: Coachman Dilga stands in Oggok
# (the map's own area name there), Rathe's only coach, which go-eqoa-server's coach
# menus leave out as no route of theirs leaves Rathe; EQOA-Data's coach map has
# Oggok's. Coachman Saca is Kerplunk Outpost's, as go-eqoa-server names them by
# where they stand (its TownAt; Live 7056: the outpost had no coach on the map).
EXTRA_TOWNS = {"Coachman Dilga": "Oggok", "Coachman Saca": "Kerplunk Outpost"}

# Towns not where EQOA-Data's sheet puts them: at this coachman's spawn.
TOWN_AT_COACH = {"Oggok": "Coachman Dilga"}
# A town's size: the spawns within this many units of its place.
TOWN_REACH = 600.0

# EQOA-Data's coach towns by the name coachtowns.go gives them (the names the
# coach menus list), where the two differ.
COACH_NAMES = {
    "Neriak": "Neriak, Nektulos",
    "Fort Seriak": "Castle Felstar",
    "Klik'Anon": "Klick'Anon",
    "Hazinak (Good)": "Hazinak-Good",
    "Hazinak (Evil)": "Hazinak-Evil",
    "Stone of Morathals (Good)": "Stone of Morathals-Good",
    "Stone of Morathals (Evil)": "Stone of Morathals-Evil",
}


def module(path, name):
    sys.path.insert(0, os.path.dirname(path))
    spec = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def server_camps(path):
    """camps.go's campDests: key -> (x, z, world, label, levels: its creatures' here)."""
    text = open(path).read()
    out = collections.OrderedDict()
    for m in re.finditer(r'"(\w+)":\s*\{NPC: "[^"]*", Near: true, X: ([-\d.]+), Y: [-\d.]+, Z: ([-\d.]+), World: (\d+), Levels: "([^"]*)", Label: "([^"]*)"\}', text):
        out[m.group(1)] = (float(m.group(2)), float(m.group(3)), int(m.group(4)), m.group(6), m.group(5))
    return out


def map_camps(path):
    """mapcamps.go's mapCamps (go-eqoa-server's tools/gen_camp_teles.py
    --map-out: EQOA-Data's map's other camps this server has, the maps'
    alone): key -> its fields."""
    out = collections.OrderedDict()
    if not os.path.exists(path):
        return out
    q = r'"((?:[^"\\]|\\.)*)"'
    for m in re.finditer(
            r'"(\w+)":\s*\{Name: ' + q + ', Map: ' + q + ', Zone: ' + q + ', Label: ' + q + ', NPC: ' + q +
            r', X: ([-\d.]+), Y: [-\d.]+, Z: ([-\d.]+), World: (\d+), Levels: ' + q + ', Guide: ' + q +
            r', MapX: ([-\d.]+), MapY: ([-\d.]+),', open(path).read()):
        g = m.groups()
        js = lambda v: json.loads('"' + v + '"')
        out[g[0]] = dict(name=js(g[1]), map=js(g[2]), zone=js(g[3]), label=js(g[4]), x=float(g[6]), z=float(g[7]),
                         world=int(g[8]), levels=js(g[9]), guide=js(g[10]), mx=float(g[11]), my=float(g[12]))
    return out


def camp_creatures(camps_go, mapcamps_go):
    """The creatures go-eqoa-server's gen_camp_teles.py names as each camp's (camps.go's campNotes, mapcamps.go's
    Creatures): key -> [name, ...]."""
    q = r'"((?:[^"\\]|\\.)*)"'
    out = {}
    for path in (camps_go, mapcamps_go):
        if not os.path.exists(path):
            continue
        for m in re.finditer(r'\t"(\w+)":\s*\{[^\n]*?Creatures: \[\]string\{([^}]*)\}', open(path).read()):
            out[m.group(1)] = [json.loads('"' + v + '"') for v in re.findall(q, m.group(2))]
    return out


def camp_reaches(teles):
    """Where each camp's creatures are looked for: key -> (names or None for the camp's own, inside(camp, x, z)). The
    FAQ's, the census's and the hand-placed camps were gathered round their own centre within their own reach; the
    camps the FAQ re-levelled (gen_camp_teles.py FAQ_LEVELS) are their kinds in the FAQ's box (within
    CREATURE_REACH x 4 of the anchor where it gave none), as the owner kept them (2026-11-14); the rest are their
    creatures within CREATURE_REACH of the camp's anchor (gen_camp_teles.py's and seed_camp_loot.py's binding)."""
    def round_(cx, cz, reach):
        return lambda c, x, z: math.hypot(x - cx, z - cz) <= reach

    out = {}
    for key, _name, _w, (cx, cz), _pattern, reach in list(getattr(teles, "FAQ_CAMPS", ())) + list(getattr(teles, "CENSUS_CAMPS", ())):
        out[key] = (None, round_(cx, cz, reach))
    for key, _aliases, (_w, cx, cz, reach), _pattern, _label in getattr(teles, "EXTRA_CAMPS", ()):
        out[key] = (None, round_(cx, cz, reach))
    for key, _w, box, names in getattr(teles, "FAQ_LEVELS", ()):
        if box:
            out[key] = (names, lambda c, x, z, b=box: b[0] <= x <= b[2] and b[1] <= z <= b[3])
        else:
            out[key] = (names, lambda c, x, z: math.hypot(x - c["at"][0], z - c["at"][1]) <= teles.CREATURE_REACH * 4)
    return out


def server_levels(rows, names, world, inside):
    """The lowest and highest npc_level of the creatures of those names (any case) in that world where inside(x, z),
    the camp's lone boss left out, and how many: (lo, hi, n), or None where none stand there."""
    want = {n.strip().lower() for n in names}
    mine = [r for r in rows if r[0] == world and r[1] in want and r[4] and inside(r[2], r[3])]
    if not mine:
        return None
    # the camp's lone boss (one spawn of its name, above every other creature, with three or more others) is not the
    # camp's range (Overlord Xrag's 66 over his children's 61-64); a rare creature the map marks is listed as one
    top = max(mine, key=lambda r: r[4])
    if len(mine) >= 4 and sum(1 for r in mine if r[1] == top[1]) == 1 and all(r[4] < top[4] for r in mine if r is not top):
        mine = [r for r in mine if r is not top]
    # nor is a lone weakling's: one spawn LONE_GAP or more levels under every other, with three or more others (the
    # one raised villager of level 20 among Sunnyvale's 24-34, the one pirate of 14 among Klick's 31-34)
    low = min(mine, key=lambda r: r[4])
    if len(mine) >= 4 and all(r[4] >= low[4] + LONE_GAP for r in mine if r is not low):
        mine = [r for r in mine if r is not low]
    lv = [r[4] for r in mine]
    return min(lv), max(lv), len(lv)


def level_range(text):
    """A level range as the server writes one ("33-40", "45") as (lo, hi)."""
    parts = [int(v) for v in text.split("-") if v.strip()]
    return (parts[0], parts[-1]) if parts else (1, 1)


def coach_towns(path):
    """coachtowns.go's coachLocationNames: coachman -> town."""
    text = open(path).read()
    block = text[text.index("var coachLocationNames"):]
    block = block[: block.index("\n}\n")]
    return dict(re.findall(r'"([^"]+)":\s*"([^"]+)"', block))


def coach_town_places(path):
    """coachtowns.go's coachTowns: town -> (x, z), Tunaria's."""
    text = open(path).read()
    block = text[text.index("var coachTowns"):]
    block = block[: block.index("\n}\n")]
    return {n: (float(x), float(z)) for n, x, z in re.findall(r'\{"([^"]+)",\s*([-\d.]+),\s*([-\d.]+)\}', block)}


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def game_zones(words_path):
    """The zone the game names at a place (world, x, z), or None off its grids: ZoneName's cell, a word of WORDS.TXT
    (a line a word, from 1), the client's spelling of it (spelling.rs's FIXES)."""
    crate = lambda f: open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "eqoa", "src", f)).read()
    src = crate("zones.rs")
    grids = {int(w): [[int(n) for n in re.findall(r"\d+", row)] for row in re.findall(r"\[([\d, ]+)\]", body)]
             for w, body in re.findall(r"const ZONES(\d): \[\[u16; \d+\]; \d+\] = \[(.*?)\n\];", src, re.S)}
    words = open(words_path, encoding="utf-8-sig").read()
    for was, now in re.findall(r'\("([^"]+)", "([^"]+)"\)', re.search(r"const FIXES:.*?;", crate("spelling.rs"), re.S).group()):
        words = words.replace(was, now)
    words = words.splitlines()

    def at(world, x, z):
        row, col = int(z / 2000) - 1, int(x / 2000) - 1
        grid = grids.get(world, [])
        if not (0 <= row < len(grid) and 0 <= col < len(grid[row])) or grid[row][col] == 641:
            return None
        return words[grid[row][col] - 1].strip()
    return at


def as_the_game_spells(name, was, zone):
    """`name` with the zone `was` in it as the game spells it, when the two are all but one name (Abyssmal Sea; the East
    Plateau's for the West's)."""
    letters = lambda s: re.sub(r"[^a-z]", "", s.lower())
    same = difflib.SequenceMatcher(None, letters(was), letters(zone)).ratio() > 0.8
    return name.replace(was, zone) if same else name


def clean_poi(name):
    """A rare creature's name off the map: the parenthesised aside gone."""
    return re.sub(r"\s*\([^)]*\)\s*", " ", name).strip()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--server", default="../go-eqoa-server")
    ap.add_argument("--eqoa-data", default="../external/EQOA-Data")
    ap.add_argument("--db", required=True)
    ap.add_argument("--check-db", help="another shard's database: says every camp whose creatures' levels differ there")
    ap.add_argument("--words", default="../claude-eqoa-iso/extracted/DATA/WORDS.TXT", help="the disc's DATA/WORDS.TXT, for the zones' names")
    ap.add_argument("--out")
    ap.add_argument("--camps-only", action="store_true",
                    help="rewrite only the camps (and the header) of the --out file, its coaches, towns and routes kept as they are")
    a = ap.parse_args()

    teles = module(os.path.join(a.server, "tools", "gen_camp_teles.py"), "gen_camp_teles")
    loot = module(os.path.join(a.server, "tools", "seed_camp_loot.py"), "seed_camp_loot")
    zones = json.load(open(os.path.join(a.eqoa_data, "Map", "zones.json")))
    placed = server_camps(os.path.join(a.server, "internal", "handlers", "camps.go"))
    specs = {s[0]: s for s in teles.CAMPS}

    # each camp: the guide's points, name, levels and note
    camps = []
    # the camps go-eqoa-server's FAQ camps tool re-levelled (its gen_camp_teles.py FAQ_LEVELED): their levels
    # here, the FAQ's, not the guide's (the owner, 2026-11-14)
    relevelled = set(getattr(teles, "FAQ_LEVELED", ()))
    extras = []  # the server's camps placed by hand (gen_camp_teles.py EXTRA_CAMPS: no guide point on the map)
    for key, (gx, gz, world, label, here) in placed.items():
        if key not in specs:
            extras.append((key, gx, gz, world, label, here))
            continue
        spec = specs[key]
        pts = [q for q in zones["pois"] if q["category"] == "camp" and q["name"] == spec[2] and q.get("note")]
        if spec[3] is not None:
            pts = [pts[i] for i in spec[3] if i < len(pts)]
        if not pts:
            sys.exit(f"{key}: no point of {spec[2]!r} on EQOA-Data's map")
        mx = sum(q["x"] for q in pts) / len(pts)
        my = sum(q["y"] for q in pts) / len(pts)
        ranges = sorted({q.get("levelRange") for q in pts if q.get("levelRange")})
        lo = min(int(r.split("-")[0]) for r in ranges)
        hi = max(int(r.split("-")[-1]) for r in ranges)
        if key in relevelled and here:
            lo, hi = level_range(here)
        note = pts[0]["note"]
        # the guide's own reminders to itself
        note = re.sub(r"\s*Needs review:.*$", "", note).strip()
        camps.append(dict(key=key, name=spec[2], label=label, world=world, at=(gx, gz), map=(mx, my), lo=lo, hi=hi, note=note, guide=True))

    # the map's other camps (no note, mostly no level range: their creatures'
    # levels here), each at the place go-eqoa-server gives it, in its zone
    others = []
    for key, c in map_camps(os.path.join(a.server, "internal", "handlers", "mapcamps.go")).items():
        lo, hi = level_range(c["levels"] if key in relevelled else (c["guide"] or c["levels"]))
        others.append(dict(key=key, name=KNOWN_AS.get(key, c["name"]), label=c["zone"], world=c["world"], at=(c["x"], c["z"]), map=(c["mx"], c["my"]),
                           lo=lo, hi=hi, note="", guide=False))

    # the map laid over the game by the camps themselves
    fits = {}
    for w in (0, 2):
        pairs = [(c["map"][0], c["map"][1], c["at"][0], c["at"][1]) for c in camps if c["world"] == w]
        (fa, fb, fc, fd), kept, n, med = teles.fit(pairs)
        fits[w] = (fa, fb, fc, fd)
        print(f"world {w}: game x = {fa:.5f} map x + {fb:.1f}, z = {fc:.5f} map y + {fd:.1f} ({kept} of {n} camps, median {med:.0f} off)", file=sys.stderr)

    # the hand-placed camps, drawn as the map's other camps at their place (the map point the camp fit's inverse)
    for key, gx, gz, world, label, here in extras:
        if world not in fits:
            continue
        fa, fb, fc, fd = fits[world]
        lo, hi = level_range(here) if here else (0, 0)
        others.append(dict(key=key, name=label[0].upper() + label[1:], label=label, world=world, at=(gx, gz),
                           map=((gx - fb) / fa, (gz - fd) / fc), lo=lo, hi=hi, note="", guide=False))

    # the map's other camps under the guide's (drawn first, so a guide camp's
    # badge is over theirs)
    camps = others + camps

    # every camp's zone: the game's own there
    zone_at = game_zones(a.words)
    for c in camps:
        zone = zone_at(c["world"], *c["at"])
        if zone is None:
            print(f"zone {c['key']:15} none the game names at {c['at']}: kept {c['label']!r}", file=sys.stderr)
            continue
        c["name"] = as_the_game_spells(c["name"], c["label"], zone)
        c["label"] = zone

    # every camp's levels: its creatures' here, the server's (Live petition 5675, 2026-11-27: the guide's siloths were
    # 45-50 on the map, the Salt Mine's 39-41); the guide's or the map's kept only where none of them stand
    named = camp_creatures(os.path.join(a.server, "internal", "handlers", "camps.go"),
                           os.path.join(a.server, "internal", "handlers", "mapcamps.go"))
    reaches = camp_reaches(teles)

    def npc_rows(path):
        con = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
        return [(int(w), n.strip().lower(), x, z, lv) for n, w, x, z, lv in
                con.execute("SELECT npc_name, world, x_coord, z_coord, npc_level FROM npcs WHERE npc_name IS NOT NULL")]

    rows = npc_rows(a.db)
    other = npc_rows(a.check_db) if a.check_db else None
    for c in camps:
        names, inside = reaches.get(c["key"], (None, None))
        names = list(names or named.get(c["key"], [])) + ALSO_THERE.get(c["key"], [])
        if inside is None:
            inside = lambda c, x, z: math.hypot(x - c["at"][0], z - c["at"][1]) <= teles.CREATURE_REACH
        here = lambda x, z, c=c, inside=inside: inside(c, x, z)
        got = server_levels(rows, names, c["world"], here)
        was = (c["lo"], c["hi"])
        if got is None:
            print(f"levels {c['key']:15} {'G' if c['guide'] else ' '} none of {names} there: kept {was[0]}-{was[1]}", file=sys.stderr)
        else:
            c["lo"], c["hi"] = got[0], got[1]
            if (c["lo"], c["hi"]) != was:
                print(f"levels {c['key']:15} {'G' if c['guide'] else ' '} {was[0]}-{was[1]} -> {c['lo']}-{c['hi']} ({got[2]} creatures)", file=sys.stderr)
        if other is not None:
            there = server_levels(other, names, c["world"], here)
            if (there and there[:2]) != (got and got[:2]):
                print(f"levels {c['key']:15} differ in --check-db: {got and got[:2]} here, {there and there[:2]} there", file=sys.stderr)

    rares = []
    for q in zones["pois"]:
        if q["category"] not in ("rare-mob", "raid-mob"):
            continue
        w = map_world(q["x"], q["y"])
        if w not in fits:
            continue
        fa, fb, fc, fd = fits[w]
        rares.append((clean_poi(q["name"]), q["category"], w, (fa * q["x"] + fb, fc * q["y"] + fd)))

    tables = loot.items_by_table(a.eqoa_data)
    for c in camps:
        near = sorted(
            (math.hypot(r[3][0] - c["at"][0], r[3][1] - c["at"][1]), r[0], r[1])
            for r in rares
            if r[2] == c["world"] and c["key"] not in NOT_RARE.get(r[0], ())
            and math.hypot(r[3][0] - c["at"][0], r[3][1] - c["at"][1]) <= RARE_REACH[c["world"]]
        )
        c["rare"] = [n + (" (raid)" if kind == "raid-mob" else "") for _, n, kind in near]
        # a rare creature's own drops, where EQOA-Data names it as their source
        own = []
        for _, n, _ in near:
            for name, _lv in tables.get(loot.table_of(n), []):
                if name not in own:
                    own.append(name)
        c["own"] = own
        biome = loot.biome_at(zones, *c["map"])[0] if c["world"] == 0 else None
        c["table"] = biome or ""
        drops = []
        if biome:
            seen = set()
            items = [(lv, name) for name, lv in tables.get(biome.lower(), []) if lv is not None and c["lo"] - DROP_SLACK <= lv <= c["hi"] + DROP_SLACK]
            for lv, name in sorted(items, key=lambda t: (-t[0], t[1].lower())):
                if name.lower() in seen:
                    continue
                seen.add(name.lower())
                drops.append(name)
                if len(drops) == DROPS:
                    break
        c["drops"] = drops
        print(f"{c['key']:15} {'G' if c['guide'] else ' '} {c['name'][:28]:28} L{c['lo']}-{c['hi']:<3} {c['table'] or '-':12} rare {c['rare']} drops {drops}", file=sys.stderr)

    # the coaches: each coachman at its spawn, its town and where it runs
    db = sqlite3.connect(f"file:{a.db}?mode=ro", uri=True)
    spawns = {r[0].strip(): r[1:] for r in db.execute("SELECT npc_name, world, x_coord, z_coord FROM npcs WHERE npc_name LIKE 'Coach%' ORDER BY id")}
    served = coach_towns(os.path.join(a.server, "internal", "entity", "coachtowns.go"))
    net = {k.strip(): [d.strip() for d in v] for k, v in json.load(open(os.path.join(a.eqoa_data, "Map", "coach_map.json"))).items()}
    ours = {v: k for k, v in COACH_NAMES.items()}

    def runs(town):
        key = COACH_NAMES.get(town, town)
        to = net.get(key)
        if to is None:
            to = [t for t, ds in net.items() if key in ds]
        return [ours.get(t, t) for t in to]

    coaches = []
    for man in sorted(spawns):
        world, x, z = spawns[man]
        town = served.get(man) or EXTRA_TOWNS.get(man, "")
        if not town:
            # a coachman the server names no town for (a GM's own, e.g. the Rathe's Coach Rubgar, the Homelands' coachmen):
            # no route to draw, and the map's coaches there are the game's own
            print(f"coach {man:22} left out: no town, world {world}", file=sys.stderr)
            continue
        to = runs(town) if town else []
        coaches.append(dict(man=man, town=town, world=int(world), at=(float(x), float(z)), to=to))
        print(f"coach {man:22} {town or '-':20} w{world} ({x:.0f}, {z:.0f}) -> {to}", file=sys.stderr)
    missing = [t for t in served.values() if not runs(t)]
    if missing:
        print(f"towns with no route on EQOA-Data's map: {missing}", file=sys.stderr)

    # the towns, each in its world, the biggest first
    places = coach_town_places(os.path.join(a.server, "internal", "entity", "coachtowns.go"))
    count = collections.Counter(q["name"] for q in zones["towns"])
    spots = [(int(r[0]), float(r[1]), float(r[2])) for r in db.execute("SELECT world, x_coord, z_coord FROM npcs")]
    towns = []
    for q in zones["towns"]:
        side = q.get("alignment", "neutral")
        name = f"{q['name']} ({side.title()})" if count[q["name"]] > 1 else q["name"]
        name = ours.get(name, name)
        w = map_world(q["x"], q["y"])
        if name in TOWN_AT_COACH:
            world, x, z = spawns[TOWN_AT_COACH[name]]
            w, at_ = int(world), (float(x), float(z))
        elif w == 0 and name in places:
            at_ = places[name]
        else:
            if w == 0:
                print(f"town {name}: not in coachTowns, placed by the fit", file=sys.stderr)
            fa, fb, fc, fd = fits[w]
            at_ = (fa * q["x"] + fb, fc * q["y"] + fd)
        size = sum(1 for sw, sx, sz in spots if sw == w and math.hypot(sx - at_[0], sz - at_[1]) <= TOWN_REACH)
        towns.append(dict(name=name, world=w, at=at_, side=side, size=size))
    towns.sort(key=lambda t: (-t["size"], t["name"]))
    for t in towns:
        print(f"town {t['name']:26} w{t['world']} ({t['at'][0]:.0f}, {t['at'][1]:.0f}) {t['side']:8} {t['size']} spawns", file=sys.stderr)

    # the routes: each pair the coach map joins once, both ends a stop (a
    # coach, else the town) of one world
    stops = {t["name"]: (t["world"], t["at"]) for t in towns}
    stops.update({c["town"]: (c["world"], c["at"]) for c in coaches if c["town"]})
    routes, left = {}, set()
    for k, ds in net.items():
        for d in ds:
            pair = tuple(sorted((ours.get(k, k), ours.get(d, d))))
            ends = [stops.get(n) for n in pair]
            if None in ends or ends[0][0] != ends[1][0]:
                left.add(pair)
                continue
            routes[pair] = (ends[0][0], ends[0][1], ends[1][1])
    routes = sorted((p, *v) for p, v in routes.items())
    print(f"{len(routes)} routes; left out (no place, or another world): {sorted(left)}", file=sys.stderr)

    out = render(camps, coaches, towns, routes)
    if a.out and a.camps_only:
        # the camps from this run, the rest as the file has it (a database of
        # another day has other coachmen)
        old = open(a.out).read()
        head = out[: out.index("pub const CAMPS")]
        block = out[out.index("pub const CAMPS"):]
        block = block[: block.index("\n];\n") + 4]
        rest = old[old.index("pub const CAMPS"):]
        rest = rest[rest.index("\n];\n") + 4:]
        out = head + block + rest
    if a.out:
        open(a.out, "w").write(out)
        print(f"{a.out}: {len(camps)} camps, {len(coaches)} coaches, {len(towns)} towns, {len(routes)} routes", file=sys.stderr)
    else:
        print(out)


def strs(v):
    return "&[" + ", ".join(rust_str(s) for s in v) + "]"


def render(camps, coaches, towns, routes):
    o = []
    o.append("// Code written by tools/gen_map_markers.py; DO NOT EDIT: change the tool and run it again.")
    o.append("//")
    o.append("// The XP camps are EQOA-Data's (github.com/Jadiction/EQOA-Data, MIT: its map's camps with a")
    o.append("// note, its XP-camp guide (guide: true), and its other camps this server has; their rare")
    o.append("// creatures and its biome loot tables' items), each at the place go-eqoa-server's")
    o.append("// tools/gen_camp_teles.py gives it (camps.go, mapcamps.go); the coaches are each coachman's")
    o.append("// spawn, the town go-eqoa-server's coach menus name for it and the towns EQOA-Data's coach map")
    o.append("// has its coach run to; the towns are EQOA-Data's, Tunaria's where go-eqoa-server's coach menus")
    o.append("// put them, and the routes its coach map's.")
    o.append("")
    o.append("use super::markers::{Camp, Coach, Route, Side, Town};")
    o.append("")
    o.append(f"pub const CAMPS: [Camp; {len(camps)}] = [")
    for c in camps:
        o.append(
            "    Camp { "
            f"name: {rust_str(c['name'])}, place: {rust_str(c['label'])}, world: {c['world']}, at: [{c['at'][0]:.1f}, {c['at'][1]:.1f}], "
            f"levels: ({c['lo']}, {c['hi']}), note: {rust_str(c['note'])}, rare: {strs(c['rare'])}, own: {strs(c['own'])}, "
            f"table: {rust_str(c['table'])}, drops: {strs(c['drops'])}, guide: {'true' if c['guide'] else 'false'} }},"
        )
    o.append("];")
    o.append("")
    o.append(f"pub const COACHES: [Coach; {len(coaches)}] = [")
    for c in coaches:
        o.append(f"    Coach {{ coachman: {rust_str(c['man'])}, town: {rust_str(c['town'])}, world: {c['world']}, at: [{c['at'][0]:.1f}, {c['at'][1]:.1f}], to: {strs(c['to'])} }},")
    o.append("];")
    o.append("")
    o.append("/// The towns, the biggest first.")
    o.append(f"pub const TOWNS: [Town; {len(towns)}] = [")
    for t in towns:
        o.append(f"    Town {{ name: {rust_str(t['name'])}, world: {t['world']}, at: [{t['at'][0]:.1f}, {t['at'][1]:.1f}], side: Side::{t['side'].title()} }}, // {t['size']} spawns about it")
    o.append("];")
    o.append("")
    o.append("/// The coach routes, each pair of towns once.")
    o.append(f"pub const ROUTES: [Route; {len(routes)}] = [")
    for (f, t), w, pa, pb in routes:
        o.append(f"    Route {{ from: {rust_str(f)}, to: {rust_str(t)}, world: {w}, a: [{pa[0]:.1f}, {pa[1]:.1f}], b: [{pb[0]:.1f}, {pb[1]:.1f}] }},")
    o.append("];")
    return "\n".join(o) + "\n"


if __name__ == "__main__":
    main()
