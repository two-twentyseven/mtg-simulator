"""Exit criteria per milestone, as commands that must succeed."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PY = sys.executable

# Section 4.9 of the project brief: each needs a design answer.
HARD_CASES = [
    "Humility and Opalescence", "Blood Moon and Urborg", "Clone copying",
    "Several replacements on one event", "Panglacial Wurm",
    "mana ability that reveals or draws", "Mindslaver", "Subgames", "Restarting",
    "Merged and melded", "Phasing with attachments", "Oblivion Ring",
    "source acting after it left", "leaves a four-player game",
]


def hard_cases() -> int:
    text = re.sub(r"\s+", " ", (ROOT / "docs/ARCHITECTURE.md").read_text())
    missing = [c for c in HARD_CASES if c not in text]
    print("missing from ARCHITECTURE.md:", missing)
    return bool(missing)


# How the card format spells keywords that it doesn't call by their names.
SPELLED = {
    "701.1": "", "701.45": "", "702.1": "",  # Not a keyword, or not in these rules.
    "701.2": r"Activated\(", "701.3": r"Attach\(|attached:", "701.4": r"Behold\(",
    "701.5": r"mana_cost:", "701.6": r"Counter\(", "701.7": r"Create\(",
    "701.8": r"Destroy\(", "701.9": r"Discard\(", "701.10": r"Multiply\(.*2",
    "701.11": r"Multiply\(.*3", "701.12": r"Exchange\w+\(", "701.13": r"to: Exile",
    "701.15": r"Goad", "701.17": r"Mill\(", "701.18": r"MayPlay\w*\(",
    "701.19": r"Regenerate\(", "701.20": r"Reveal\(", "701.21": r"Sacrifice\(",
    "701.23": r"Search\(", "701.24": r"Shuffle\(", "701.26": r"\bUntap\(",
    "701.38": r"Vote\(", "701.40": r"manifested: true|Manifest", "701.41": r"// Support \d",
    "701.54": r"act: Tempt", "701.55": r"VillainousChoice\(", "701.58": r"Cloak|cloak",
    "701.67": r"Waterbend\(", "701.69": r"Heal\(", "702.5": r"Enchant\(",
    "702.14": r"Landwalk\(", "702.37": r"Morph\(", "702.106": r"HiddenAgenda\(", "702.139": r"Companion\(",
    "701.27": r"Transform\(", "701.28": r"MoreThanMeetsTheEye", "701.42": r"Meld\(",
    "701.49": r"Venture\(", "701.51": r"act: OpenAttraction", "701.52": r"word: Visit",
    "702.145": r"Keyword\(Daybound\)", "702.160": r"Prototype\(",
    "702.168": r"[Dd]isguise",
}


def fixtures() -> int:
    """Each keyword of 701 and 702 is on a fixture card, unless it waits for a later milestone."""
    sys.path.insert(0, str(ROOT / "rules"))
    import ledger

    entries = ledger.read_ledger()
    cards = "\n".join(p.read_text() for p in (ROOT / "crates/cards/data").glob("*.ron"))
    text = next((ROOT / "rules/source").glob("*.txt")).read_text()
    missing = []
    for rule, title in re.findall(r"^(70[12]\.\d+)\. ([A-Z].*)$", text, re.M):
        if entries[rule]["status"] == "todo":
            continue
        name = "".join(w.capitalize() for w in re.split(r"[^A-Za-z]+", title))
        plain = rf"Keyword\({name}\)|(?:word|act): {name}\b"
        if not re.search(SPELLED.get(rule, plain), cards):
            missing.append(f"{rule} {title}")
    print(f"{len(missing)} without a card:", ", ".join(missing))
    return bool(missing)


def section_done(*prefixes: str) -> int:
    """No rule in these sections may still be `todo`."""
    sys.path.insert(0, str(ROOT / "rules"))
    import ledger

    left = [i for i, e in ledger.read_ledger().items()
            if e["status"] == "todo" and i.startswith(prefixes)]
    print(f"{len(left)} todo:", " ".join(left[:40]))
    return bool(left)


def examples() -> int:
    """Each example of an `implemented` rule has a test, or a reason why it has none yet."""
    sys.path.insert(0, str(ROOT / "rules"))
    import ledger

    left = [f"{i}#{n}" for i, e in ledger.read_ledger().items() if e["status"] == "implemented"
            for n, x in enumerate(e.get("examples", []), 1) if not x["tests"] and not x.get("note")]
    print(f"{len(left)} examples without a test or a reason:", " ".join(left[:40]))
    return bool(left)


def later(n: str, *prefixes: str) -> int:
    """A rule in these sections that is still `todo` has a note naming a milestone after
    this one, such as "M5: ..."."""
    sys.path.insert(0, str(ROOT / "rules"))
    import ledger

    def is_later(note: str) -> bool:
        m = re.match(r"M(\d+): ", note)
        return bool(m) and int(m[1]) > int(n)

    left = [i for i, e in ledger.read_ledger().items()
            if e["status"] == "todo" and i.startswith(prefixes)
            and not is_later(e.get("note", ""))]
    print(f"{len(left)} left:", " ".join(left[:40]))
    return bool(left)


def finished() -> int:
    """Nothing is `todo`, and what is `deferred` says what is missing and why."""
    sys.path.insert(0, str(ROOT / "rules"))
    import ledger

    entries = ledger.read_ledger()
    todo = [r for r, e in entries.items() if e["status"] == "todo"]
    deferred = {r: e.get("note", "") for r, e in entries.items() if e["status"] == "deferred"}
    vague = [r for r, note in deferred.items() if len(note) < 60]
    print("still to do:", todo)
    for rule, note in deferred.items():
        print(f"deferred {rule}: {note}")
    print("deferred without a specific reason:", vague)
    return bool(todo or vague)


def criteria(n: int) -> list[tuple[str, list[str]]]:
    me = [PY, str(Path(__file__).resolve())]
    return {
        0: [("hard cases designed", [*me, "hard_cases"])],
        1: [("10,000 random games", ["uv", "run", "--quiet", "python", "python/examples/random_games.py",
                                      "--games", "10000", "--check"])],
        2: [("sections 1 and 6 done or for later", [*me, "later", "2", "1", "60", "610"])],
        3: [("sections 5 and 310 done or for later", [*me, "later", "3", "50", "51", "310"])],
        4: [("continuous effects, copying, and face-down objects done or for later",
             [*me, "later", "4", "604", "611", "612", "613", "707", "708", "701.12", "208"]),
            ("sections 1, 5, and 6 and battles done or for later",
             [*me, "later", "4", "1", "5", "60", "310"])],
        5: [("replacement and prevention effects done or for later",
             [*me, "later", "5", "1", "5", "6", "701.19", "701.40", "707", "708"])],
        6: [("keyword actions and abilities, and sections 1, 5, 6, 707, and 708, done or for later",
             [*me, "later", "6", "1", "5", "6", "701", "702", "707", "708"]),
            ("each keyword on a fixture card", [*me, "fixtures"]),
            ("examples tested", [*me, "examples"])],
        7: [("sections 1 to 7 done or for later", [*me, "later", "7", *"1234567"]),
            ("examples tested", [*me, "examples"])],
        8: [("all rules done or for later", [*me, "later", "8", *"123456789"]),
            ("examples tested", [*me, "examples"])],
        9: [("all rules done or for later", [*me, "later", "9", *"123456789"]),
            ("100 random games per second and core",
             ["cargo", "run", "--quiet", "--release", "-p", "mtg-sim", "--example", "speed",
              "--", "100"])],
        10: [("no rule left to do, and a reason for each deferred one", [*me, "finished"]),
             ("examples tested", [*me, "examples"]),
             ("each keyword on a fixture card", [*me, "fixtures"]),
             ("card reference up to date", [PY, "rules/gen_reference.py", "--check"])],
    }.get(n, [("criteria not written yet", ["false"])])


if __name__ == "__main__":
    raise SystemExit(globals()[sys.argv[1]](*sys.argv[2:]))
