#!/usr/bin/env python3
"""Generate crates/engine/src/expansions.rs from the lists of names in CR 206.3."""

import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cr_parse

LISTS = [("ARABIAN_NIGHTS", "206.3a", ","), ("ANTIQUITIES", "206.3b", ","),
         ("HOMELANDS", "206.3c", ";")]
HEAD = '''//! Generated from CR 206.3a-c by rules/gen_expansions.py. Do not edit.

use serde::{Deserialize, Serialize};

/// Expansions that cards refer to: "with a name originally printed in ...". [CR 206.3]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Expansion {
    ArabianNights,
    Antiquities,
    Homelands,
}

impl Expansion {
    /// Whether this name was originally printed in it. [CR 206.3a, 206.3b, 206.3c]
    pub(crate) fn has(self, name: &str) -> bool {
        let names = match self {
            Expansion::ArabianNights => ARABIAN_NIGHTS,
            Expansion::Antiquities => ANTIQUITIES,
            Expansion::Homelands => HOMELANDS,
        };
        names.contains(&name)
    }
}
'''

doc, _ = cr_parse.load()
text = {r.id: r.text for r in doc.rules}
out = HEAD
for const, rule, between in LISTS:
    names = text[rule].split("Those names are ")[1].rstrip(". ").split(between)
    names = [re.sub("^and ", "", n.strip()).replace("’", "'") for n in names]
    print(const, len(names), names[:2], names[-1])
    out += f"\nconst {const}: &[&str] = &[\n"
    out += "".join(f'    "{n}",\n' for n in names) + "];\n"

path = cr_parse.ROOT.parent / "crates/engine/src/expansions.rs"
path.write_text(out)
subprocess.run(["rustfmt", "--edition", "2024", str(path)], check=True)
