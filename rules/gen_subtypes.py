#!/usr/bin/env python3
"""Generate crates/engine/src/subtypes.rs from the lists in CR 205.3."""

import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cr_parse

LISTS = [("Artifact", "205.3g"), ("Enchantment", "205.3h"), ("Land", "205.3i"),
         ("Planeswalker", "205.3j"), ("Spell", "205.3k"), ("Creature", "205.3m"),
         ("Plane", "205.3n"), ("Dungeon", "205.3p"), ("Battle", "205.3q")]


def names(kind: str, text: str) -> list[str]:
    if kind in ("Dungeon", "Battle"):
        return [re.search(r"type is (\w+)\.", text)[1]]
    lead = r"one word long: " if kind == "Creature" else r".*types are "
    body = re.search(lead + r"([A-Z].+?)\.(?: Of that list|$)", text.split(" Of that list")[0])[1]
    # "(see rule 717)" asides, and one-/two-word notes in 205.3m.
    body = re.sub(r"\s*\([^)]*\)", "", body)
    out = [re.sub(r"^and ", "", x.strip()) for x in body.split(",")]
    if kind == "Creature":
        out.append("Time Lord")  # listed separately, as the one two-word type
    assert all(re.fullmatch(r"[A-Z][\w’ -]*", x) for x in out), out
    return [x.replace("’", "'") for x in out]


doc, _ = cr_parse.load()
text = {r.id: r.text for r in doc.rules}
rows = []
for kind, rule in LISTS:
    got = names(kind, text[rule])
    print(kind, len(got), got[:3], got[-2:])
    # A name such as Spacecraft can be in two lists; the kind tells them apart.
    rows += [f'    ("{n}", SubtypeKind::{kind}),' for n in sorted(got)]

out = cr_parse.ROOT.parent / "crates/engine/src/subtypes.rs"
out.write_text(
    "//! Generated from CR 205.3 by rules/gen_subtypes.py. Do not edit.\n\n"
    "use crate::types::SubtypeKind;\n\n"
    "/// Every subtype in the pinned CR with the card type it belongs to.\n"
    "/// [CR 205.3b, 205.3g, 205.3h, 205.3i, 205.3j, 205.3k, 205.3m, 205.3n, 205.3p, 205.3q]\n"
    "pub const SUBTYPES: &[(&str, SubtypeKind)] = &[\n" + "\n".join(rows) + "\n];\n")
subprocess.run(["rustfmt", "--edition", "2024", str(out)], check=True)
