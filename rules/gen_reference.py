#!/usr/bin/env python3
"""Write docs/CARD_REFERENCE.md: every type of the card format, from the Rust definitions.

gen_reference.py           write it
gen_reference.py --check   fail if it isn't up to date
"""

import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/engine/src"
OUT = ROOT / "docs/CARD_REFERENCE.md"
# Types that are written as text or a list, however they are defined.
WRITTEN = {
    "ManaCost": 'text: `"{2}{W/U}{X}"`; `"{0}"` is a cost of zero',
    "Subtype": 'text: `"Elf"`, `"Power-Plant"`; only those of CR 205.3',
    "CounterKind": 'text: `"+1/+1"`, `"loyalty"`, `"flying"`',
    "ColorSet": "a list of `Color`",
    "CardTypes": "a list of `CardType`",
    "Supertypes": "a list of `Supertype`",
    "Slot": "text: a name that you choose for something remembered during a body",
    "Effects": "a list of `Effect`",
    "ObjId": "an object in a game: never on a card, only the engine writes it",
}
PLAIN = {
    "Arc<str>": "text",
    "String": "text",
    "bool": "true or false",
    "u8": "number",
    "u32": "number",
    "i32": "number",
    "usize": "number",
}
INTRO = """# Reference of the card format

Written by `rules/gen_reference.py` from the types in `crates/engine/src`; don't edit it.
[`CARD_FORMAT.md`](CARD_FORMAT.md) says how to choose among these.

How to read it: `Name(A, B)` and `Name(a: A, b: B)` are written just like that, with values of the
types `A` and `B`. A part with `?` can be left out. `[A]` is a list, `A or None` is `Some(..)` or
`None`. Numbers in brackets are the rules that something is about.
"""


@dataclass
class Item:
    """A type, a variant of one, or a part of either."""

    name: str
    doc: str = ""
    #: What follows the name: the type of a part, or what is between the parentheses.
    form: str = ""
    optional: bool = False
    parts: list["Item"] = field(default_factory=list)


@dataclass
class Type(Item):
    enum: bool = False


def closing(text: str, start: int) -> int:
    """Where the bracket at `start` is closed."""
    pairs = {"(": ")", "{": "}", "[": "]", "<": ">"}
    depth, close = 0, pairs[text[start]]
    for i in range(start, len(text)):
        if text[i] == text[start]:
            depth += 1
        elif text[i] == close:
            depth -= 1
            if depth == 0:
                return i
    raise ValueError(f"never closed: {text[start : start + 60]!r}")


def entries(body: str) -> list[tuple[str, str, str]]:
    """The entries of a definition, each with its comment, its attributes, and the rest."""
    found, i = [], 0
    while True:
        doc, attributes = [], ""
        while m := re.compile(r"\s*(///?[^\n]*\n|#\[)").match(body, i):
            if m[1].startswith("//"):
                if m[1].startswith("///"):
                    doc.append(m[1][3:].strip())
                i = m.end()
            else:
                end = closing(body, m.end() - 1)
                attributes += body[m.end() : end] + " "
                i = end + 1
        rest = body[i:].lstrip()
        if not rest:
            return found
        i = len(body) - len(rest)
        j = i
        while j < len(body) and body[j] != ",":
            j = closing(body, j) + 1 if body[j] in "({[<" else j + 1
        found.append((" ".join(doc), attributes, body[i:j].strip()))
        i = j + 1


def named_parts(body: str) -> list[Item]:
    parts = []
    for doc, attributes, text in entries(body):
        name, form = text.removeprefix("pub ").split(":", 1)
        if "pub(" in name or re.search(r"\bskip\b", attributes):
            continue
        renamed = re.search(r'rename = "(\w+)"', attributes)
        optional = "default" in attributes
        name = renamed[1] if renamed else name.strip().removeprefix("r#")
        parts.append(Item(name, doc, written(form), optional))
    return parts


def written(form: str) -> str:
    """A Rust type in the words of the reference."""
    form = re.sub(r"\s+", " ", form).strip().rstrip(",")
    if form in PLAIN:
        return PLAIN[form]
    if m := re.fullmatch(r"(\w+)<(.*)>", form):
        inner = m[2]
        if m[1] in ("Arc", "Box"):
            return written(inner.strip("[]") if inner.startswith("[") else inner)
        if m[1] in ("Vec", "Shared", "BTreeSet"):
            return f"[{written(inner)}]"
        if m[1] == "Option":
            return f"{written(inner)} or None"
        if m[1] == "BTreeMap":
            key, value = inner.split(",", 1)
            return f"{{{written(key)}: {written(value)}}}"
    if form.startswith("("):
        return "(" + ", ".join(written(t) for _, _, t in entries(form[1:-1])) + ")"
    return form.split("::")[-1]


def read(path: Path) -> list[Type]:
    text = path.read_text()
    found = []
    start = re.compile(r"((?:^(?:///[^\n]*|#\[[^\n]*)\n)*)^pub (enum|struct) (\w+) ?(?=\{)", re.M)
    for m in start.finditer(text):
        if "Deserialize" not in m[1] and m[3] not in ("Keyword", "Named", "Written"):
            continue
        doc = " ".join(x[3:].strip() for x in m[1].splitlines() if x.startswith("///"))
        body = text[m.end() + 1 : closing(text, m.end())]
        body = re.sub(r"\s*(?<!/)//(?!/)[^\n]*(?=\n)", "", body)
        t = Type(m[3], doc, enum=m[2] == "enum")
        if not t.enum:
            t.parts = named_parts(body)
        for doc, attributes, entry in entries(body) if t.enum else []:
            v = re.match(r"\w+", entry)
            if not v or re.search(r"\bskip\b", attributes):
                continue
            rest = entry[v.end() :].strip()
            item = Item(v[0], doc)
            if rest.startswith("("):
                item.form = written(rest) if rest.count(",") else f"({written(rest[1:-1])})"
            elif rest.startswith("{"):
                item.parts = named_parts(rest[1:-1])
                item.form = "{}"
            t.parts.append(item)
        found.append(t)
    # Lists of plain names, from a macro.
    if m := re.search(r"^flags! (?=\{)", text, re.M):
        body = text[m.end() + 1 : closing(text, m.end())]
        for x in re.finditer(r"((?: *///[^\n]*\n)+) *(\w+) \{([^}]*)\}", body):
            doc = " ".join(d.strip()[3:].strip() for d in x[1].splitlines())
            names = [Item(n) for n in re.findall(r"\w+", x[3])]
            found.append(Type(x[2], doc, enum=True, parts=names))
    return found


def cell(text: str) -> str:
    return text.replace("|", "\\|")


def show(t: Type, known: set[str]) -> str:
    def shape(p: Item) -> str:
        return f"{p.name}{'?' if p.optional else ''}: {p.form}"

    lines = [f"## {t.name}", ""]
    if t.doc:
        lines += [t.doc, ""]
    if t.enum and all(not p.doc and not p.form for p in t.parts):
        lines += ["One of " + ", ".join(f"`{p.name}`" for p in t.parts) + ".", ""]
        return "\n".join(lines)
    lines += ["| | |", "|---|---|"]
    for p in t.parts:
        if not t.enum:
            lines.append(f"| `{cell(shape(p))}` | {cell(p.doc)} |")
            continue
        form = f"({', '.join(shape(q) for q in p.parts)})" if p.form == "{}" else p.form
        doc = [p.doc] if p.doc else []
        doc += [f"`{q.name}`: {q.doc}" for q in p.parts if q.doc]
        lines.append(f"| `{cell(p.name + form)}` | {cell('<br>'.join(doc))} |")
    used = {w for p in t.parts for w in uses(p)}
    see = sorted(used & known - {t.name})
    if see:
        lines += ["", "See " + ", ".join(f"[{n}](#{n.lower()})" for n in see) + "."]
    return "\n".join([*lines, ""])


def uses(p: Item) -> list[str]:
    """The types in a part or variant."""
    return re.findall(r"\w+", " ".join([p.form, *(q.form for q in p.parts)]))


def reference() -> str:
    types: dict[str, Type] = {}
    for path in [SRC / "card.rs", *sorted(p for p in SRC.glob("*.rs") if p.name != "card.rs")]:
        for t in read(path):
            types.setdefault(t.name, t)
    # Those that a card can have in it, in the order in which one meets them.
    order, i = ["CardDef"], 0
    while i < len(order):
        for p in types[order[i]].parts:
            for name in uses(p):
                if name in types and name not in order and name not in WRITTEN:
                    order.append(name)
            for name in re.findall(r"`(\w+)`", " ".join(WRITTEN.get(w, "") for w in uses(p))):
                if name in types and name not in order:
                    order.append(name)
        i += 1
    text = [INTRO, "## Written as text or lists", "", "| | |", "|---|---|"]
    text += [f"| `{n}` | {how} |" for n, how in WRITTEN.items()]
    text += ["", *(show(types[n], set(order)) for n in order)]
    return "\n".join(text).rstrip() + "\n"


def main() -> None:
    new = reference()
    if sys.argv[1:] == ["--check"]:
        if not OUT.exists() or OUT.read_text() != new:
            sys.exit("docs/CARD_REFERENCE.md is out of date: run rules/gen_reference.py")
        return
    OUT.write_text(new)
    print(f"wrote {OUT.relative_to(ROOT)}: {new.count(chr(10))} lines")


if __name__ == "__main__":
    main()
