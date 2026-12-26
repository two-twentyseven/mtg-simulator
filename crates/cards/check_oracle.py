#!/usr/bin/env python3
"""Compare the card files with current Oracle data from Scryfall.

    cargo run -q -p mtg-cards --example dump | python3 crates/cards/check_oracle.py

Mana cost, colors, color identity, types, and power/toughness are compared automatically. Oracle
text is printed for cards that have any, to be compared by eye. So are the names, costs, and sizes
on sticker sheets.
"""

import json
import sys
import time
import urllib.request

ours, sheets, identities = json.load(sys.stdin)
theirs = {}
# The combined face of a meld pair is an entry of its own.
melded = [c.get("other", {}).get("Meld", {}).get("into") for c in ours]
wanted = [c["name"] for c in ours + [m for m in melded if m] + sheets]
for i in range(0, len(wanted), 75):
    body = {"identifiers": [{"name": n} for n in wanted[i : i + 75]]}
    req = urllib.request.Request(
        "https://api.scryfall.com/cards/collection",
        json.dumps(body).encode(),
        {"Content-Type": "application/json", "Accept": "application/json",
         "User-Agent": "card-fixture-check/1.0"},
    )
    with urllib.request.urlopen(req) as r:
        got = json.load(r)
    for c in got["data"]:
        theirs[c["name"].split(" // ")[0]] = c
    time.sleep(0.2)

# Each face of a card is compared by itself.
faces = []
for c in ours:
    t = theirs.get(c["name"])
    faces.append((c, t["card_faces"][0] if t and "card_faces" in t else t))
    for layout, other in c.get("other", {}).items():
        if layout == "Prototype":
            continue  # Oracle data has it only as text.
        if layout == "Meld":
            if other.get("into"):
                faces.append((other["into"], theirs.get(other["into"]["name"])))
            continue
        faces.append((other, t and t["card_faces"][1]))

bad = 0
for c, t in faces:
    if t is None:
        print(f"NOT FOUND {c['name']}")
        bad += 1
        continue
    words = c.get("supertypes", []) + c["types"]
    line = " ".join(words) + (" — " + " ".join(c["subtypes"]) if c.get("subtypes") else "")
    # Our type order is canonical, not the printed one, so compare as sets.
    same = lambda a, b: set(a.split()) == set(b.split())  # noqa: E731
    pt = lambda v: None if v is None else str(v)  # noqa: E731
    star = lambda v: v and {"*": "0", "1+*": "1", "*+1": "1"}.get(v, v)  # noqa: E731
    if "Spacecraft" in c.get("subtypes", []) and "Creature" not in c["types"]:
        # Only what a static ability gives it on the battlefield (CR 722.2c).
        t = {k: v for k, v in t.items() if k not in ("power", "toughness")}
    checks = {
        "mana cost": (c.get("mana_cost", ""), t.get("mana_cost", "")),
        "types": (line, t["type_line"]) if not same(line, t["type_line"]) else (0, 0),
        # A star counts as 0 where the ability that defines it doesn't apply.
        "power": (pt(c.get("power")), star(t.get("power"))),
        "toughness": (pt(c.get("toughness")), star(t.get("toughness"))),
        "loyalty": (pt(c.get("loyalty")), t.get("loyalty")),
        "defense": (pt(c.get("defense")), t.get("defense")),
        # Of vanguards. [CR 211.1, 212.1]
        "hand modifier": (c.get("hand_modifier", 0), int(t.get("hand_modifier") or 0)),
        "life modifier": (c.get("life_modifier", 0), int(t.get("life_modifier") or 0)),
        "color indicator": ("".join(sorted(x[0] if x != "Blue" else "U"
                                           for x in c.get("color_indicator", []))),
                            "".join(sorted(t.get("color_indicator", [])))),
    }
    for what, (a, b) in checks.items():
        if a != b:
            print(f"MISMATCH {c['name']}: {what}: ours {a!r}, Oracle {b!r}")
            bad += 1
    lights = t.get("attraction_lights")
    if lights is not None and lights not in c.get("lights", []):
        print(f"MISMATCH {c['name']}: no lights {lights}")
        bad += 1
    if t.get("oracle_text"):
        print(f"{c['name']}: {t['oracle_text']!r}")
# There, basic land types count for the color identity (CR 903.5d has them apart from it).
made = {"Plains": "White", "Island": "Blue", "Swamp": "Black", "Mountain": "Red", "Forest": "Green"}
for c, identity in zip(ours, identities, strict=True):
    sides = [c, *(o for k, o in c.get("other", {}).items() if k != "Meld")]
    kinds = [t for side in sides if isinstance(side, dict) for t in side.get("subtypes", [])]
    mine = {*identity, *(made[t] for t in kinds if t in made)}
    letters = sorted("U" if x == "Blue" else x[0] for x in mine)
    if c["name"] in theirs and letters != sorted(theirs[c["name"]]["color_identity"]):
        print(f"MISMATCH {c['name']}: color identity: ours {letters}, "
              f"Oracle {theirs[c['name']]['color_identity']}")
        bad += 1
for s in sheets:
    text = theirs[s["name"]]["oracle_text"].split("\n") if s["name"] in theirs else []
    lines = [line.partition(" — ") for line in text]
    costs = [cost.count("{TK}") for cost, _, _ in lines]
    abilities = [cost for cost, _ in s["abilities"]]
    sizes = [f"{p}/{t}" for _, p, t in s["sizes"]]
    mine = (" ".join(s["names"]), abilities + [cost for cost, _, _ in s["sizes"]], sizes)
    if mine != (s["name"], costs, [what for _, _, what in lines[len(abilities):]]):
        print(f"MISMATCH {s['name']}: ours {mine}, Oracle {text}")
        bad += 1
    print(f"{s['name']}: {text}")
print(f"{len(ours)} cards and {len(sheets)} sticker sheets checked, {bad} problems")
sys.exit(bool(bad))
