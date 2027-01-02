"""Games that the program of `crates/bot` played, and what was seen and chosen in them."""

from __future__ import annotations

import json
import subprocess
from dataclasses import dataclass, fields
from pathlib import Path
from typing import Any

import numpy as np
import torch

ROOT = Path(__file__).resolve().parents[2]
PROGRAM = ROOT / "target/bot/mtg-bot"


def build() -> None:
    """Makes sure that the program is that of the code as it is now."""
    subprocess.run(
        ["cargo", "build", "-q", "--profile", "bot", "-p", "mtg-bot"], cwd=ROOT, check=True
    )


def words() -> list[str]:
    """Those of the definitions of all cards, for a new network."""
    done = subprocess.run([PROGRAM, "words"], capture_output=True, text=True, check=True)
    out: list[str] = json.loads(done.stdout)
    return out


def play(
    program: Path = PROGRAM, seconds: float | None = None, **options: object
) -> dict[str, Any]:
    """Games between two pilots. See the top of `crates/bot/src/main.rs`.

    After so many `seconds` it is an error: one game that never ends would hold up all that follows.
    """
    args = [f"{k}={v}" for k, v in options.items()]
    done = subprocess.run([program, "play", *args], capture_output=True, text=True, timeout=seconds)
    if done.returncode:
        raise RuntimeError(f"mtg-bot play {' '.join(args)}: {done.stderr.strip()}")
    result: dict[str, Any] = json.loads(done.stdout)
    # Errors of the engine, with the numbers that repeat them.
    for line in done.stderr.splitlines():
        if line.startswith("BROKEN"):
            print(line, flush=True)
    return result


def compare(
    program: Path, net: Path, decks: str, how: str, seed: int, out: Path, seconds: float = 600
) -> dict[str, Any]:
    """What several answers to the same decision are worth. `how`: games, one of how many decisions, worlds, turns."""
    args: list[str | Path] = ["compare", net, decks, *how.split(","), str(seed), out]
    done = subprocess.run([program, *args], capture_output=True, text=True, timeout=seconds)
    if done.returncode:
        raise RuntimeError(f"mtg-bot compare {how}: {done.stderr.strip()}")
    for line in done.stderr.splitlines():
        if line.startswith("BROKEN"):
            print(line, flush=True)
    result: dict[str, Any] = json.loads(done.stdout)
    return result


@dataclass
class Games:
    """Steps, one after the other: each is one pick of a player. Those of one player in one game follow each other.

    What a step has several of, objects and options, is in one long list for all of them, with the number
    of the step that each belongs to.
    """

    globals: torch.Tensor
    chance: torch.Tensor
    value: torch.Tensor
    #: What the opponent really held (`truly_holds` in `think.rs`): only to learn to guess it.
    hidden: torch.Tensor
    result: torch.Tensor
    #: Among the options of its step.
    chosen: torch.Tensor
    trajectory: torch.Tensor
    object_step: torch.Tensor
    #: Which of the distinct objects it is.
    object_row: torch.Tensor
    object_group: torch.Tensor
    object_count: torch.Tensor
    option_step: torch.Tensor
    option_about: torch.Tensor
    #: Among all objects; the one after the last stands for "nothing".
    option_from: torch.Tensor
    option_to: torch.Tensor
    taken_step: torch.Tensor
    taken: torch.Tensor
    #: The distinct objects.
    row_card: torch.Tensor
    row_about: torch.Tensor
    #: The distinct cards.
    card_identity: torch.Tensor
    card_features: torch.Tensor
    #: The words of their definitions (`crates/bot/src/cards.rs`): for each the card, the ability, and which of the
    #: distinct kinds it is.
    node_card: torch.Tensor
    node_ability: torch.Tensor
    node_kind: torch.Tensor
    kinds: torch.Tensor
    #: What has to do with what, among all objects. After "nothing" come the player and the opponent.
    link_step: torch.Tensor
    link_bond: torch.Tensor
    link_from: torch.Tensor
    link_to: torch.Tensor

    def __len__(self) -> int:
        return len(self.chosen)

    def first_option(self) -> torch.Tensor:
        """Where the options of each step begin."""
        counts = torch.bincount(self.option_step, minlength=len(self))
        return counts.cumsum(0) - counts

    def spans(self) -> dict[str, tuple[torch.Tensor, torch.Tensor]]:
        """How many objects, options and so on each step has, and where they begin. Worked out once."""
        if not hasattr(self, "_spans"):
            self._spans = {}
            for name in ("object", "option", "taken", "link"):
                counts = torch.bincount(getattr(self, f"{name}_step"), minlength=len(self))
                self._spans[name] = counts, counts.cumsum(0) - counts
            counts = torch.bincount(self.node_card, minlength=len(self.card_identity))
            self._spans["node"] = counts, counts.cumsum(0) - counts
        return self._spans

    def options_of(self, steps: torch.Tensor) -> torch.Tensor:
        return part(self.spans()["option"], steps)[0]

    def pick(self, steps: torch.Tensor, parts: bool = True) -> Games:
        """Only these steps, in this order. Bonds and words are only for networks with `parts`."""
        spans = self.spans()
        objects, object_step, object_shift = part(spans["object"], steps)
        options, option_step, _ = part(spans["option"], steps)
        takens, taken_step, _ = part(spans["taken"], steps)
        links, link_step, _ = part(spans["link"], steps if parts else steps[:0])
        none = len(self.object_step)
        rows, object_row = occurring(self.object_row[objects], len(self.row_card))
        cards, row_card = occurring(self.row_card[rows], len(self.card_identity))
        nodes, node_card, _ = part(spans["node"], cards if parts else cards[:0])
        kinds, node_kind = occurring(self.node_kind[nodes], len(self.kinds))

        def moved(old: torch.Tensor, step: torch.Tensor) -> torch.Tensor:
            return torch.where(old >= none, old - none + len(objects), old + object_shift[step])

        kept = {
            "object_step": object_step,
            "option_step": option_step,
            "taken_step": taken_step,
            "option_from": moved(self.option_from[options], option_step),
            "option_to": moved(self.option_to[options], option_step),
            "taken": moved(self.taken[takens], taken_step),
            "object_row": object_row,
            "row_card": row_card,
            "row_about": self.row_about[rows],
            "card_identity": self.card_identity[cards],
            "card_features": self.card_features[cards],
            "node_card": node_card,
            "node_ability": self.node_ability[nodes],
            "node_kind": node_kind,
            "kinds": self.kinds[kinds],
            "link_step": link_step,
            "link_bond": self.link_bond[links],
            "link_from": moved(self.link_from[links], link_step),
            "link_to": moved(self.link_to[links], link_step),
        }
        for f in fields(self):
            if f.name not in kept:
                which = {"object": objects, "option": options}.get(f.name.split("_")[0], steps)
                kept[f.name] = getattr(self, f.name)[which]
        return Games(**kept)


def occurring(x: torch.Tensor, count: int) -> tuple[torch.Tensor, torch.Tensor]:
    """The distinct numbers in `x`, all below `count`, and for each of `x` which of those it is. Without sorting."""
    place = torch.zeros(count, dtype=torch.int32)
    place[x] = 1
    distinct = place.nonzero()[:, 0]
    place[distinct] = torch.arange(len(distinct), dtype=torch.int32)
    return distinct, place[x].long()


def part(
    span: tuple[torch.Tensor, torch.Tensor], steps: torch.Tensor
) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """The places of what belongs to these steps, the new step of each, and how far each step's have moved."""
    counts, first = span
    n = counts[steps]
    step = torch.repeat_interleave(torch.arange(len(steps)), n)
    now = n.cumsum(0) - n
    shift = now - first[steps]
    return torch.arange(int(n.sum())) - shift[step], step, shift


def read(path: Path) -> tuple[Games, list[list[Any]]]:
    """The steps, and for each game: the decks, the result, the turns, and whether it was given up."""
    with open(path, "rb") as f:
        head = json.loads(f.readline())
        a = {}
        for name, kind, shape in head["lists"]:
            flat = np.fromfile(f, dtype=kind, count=int(np.prod(shape)))
            if flat.size != np.prod(shape):
                raise ValueError(f"{path} is cut off in {name}")
            t = torch.from_numpy(flat.reshape(shape))
            a[name] = t.float() if kind != "<i4" else t.long()
        if f.read(1):
            raise ValueError(f"{path} has more than its first line says")

    def step(counts: torch.Tensor) -> torch.Tensor:
        return torch.repeat_interleave(torch.arange(len(counts)), counts)

    counts = a.pop("objects")
    first, none = counts.cumsum(0) - counts, len(a["object_row"])
    option_step, taken_step = step(a.pop("options")), step(a.pop("takens"))
    for name in ("option_from", "option_to"):
        a[name] = torch.where(a[name] < 0, none, a[name] + first[option_step])
    a["taken"] = a["taken"] + first[taken_step]
    a["link_step"] = step(a.pop("links"))
    for name in ("link_from", "link_to"):
        # Behind the objects of its step come the two players.
        player = a[name] - counts[a["link_step"]]
        a[name] = torch.where(player >= 0, none + 1 + player, a[name] + first[a["link_step"]])
    a["node_card"] = step(a.pop("card_nodes"))
    # Most words are on many cards.
    a["kinds"], a["node_kind"] = a["node_kind"].view(-1, 6).unique(dim=0, return_inverse=True)
    a["object_count"] = a["object_count"].float()
    games = Games(object_step=step(counts), option_step=option_step, taken_step=taken_step, **a)
    return games, head["games"]
