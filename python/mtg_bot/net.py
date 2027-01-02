"""The network, as it learns. `crates/bot/src/mind.rs` has the same for playing."""

from __future__ import annotations

import json
import math
import os
from collections.abc import Collection, Mapping, Sequence
from pathlib import Path
from typing import Any

import numpy as np
import torch
from torch import nn

from .games import Games
from .pool import Pool

#: As in `crates/bot/src`: what a card, the game, an object, and an option are made of, and the places.
FEATURES, PLAIN, GLOBALS, OBJECT, OPTION, GROUPS = 280, 24, 168, 48, 72, 10
#: What is worked out about the game and about an option (`think.rs`). It comes after the rest.
THINK, WEIGH = 74, 16
#: What is remembered of the opponent (`memory.rs`), after that.
MEMORY = 14
#: Questions about the opponent's hand that a network with the part `guess` learns to answer.
HIDDEN = ("trick", "counterspell", "fast removal", "slow removal", "creature", "land")
#: Kinds of bonds between objects, abilities of a card that are told apart, and places of brothers in a definition.
BONDS, ABILITIES, PLACES = 6, 7, 8
HEADS = 4
#: How wide the layers are.
SIZES = {
    "card": 64,
    "object1": 96,
    "object": 64,
    "state": 256,
    "value": 64,
    "query": 96,
    "look": 32,
}
#: What a network can have besides the simplest one. Each predicts better, and none has yet earned its time in
#: self-play, so that a new network has none of them (`docs/BOT.md`, 22).
PARTS = ("facts", "memory", "peek", "guess", "nodes", "bonds", "pair", "which", "look", "even")
#: Lists with a row for each word, card, or bond: these are written down as they are.
TABLES = ("identity", "word", "up", "upper", "place", "bonds", "players")


class Net(nn.Module):
    def __init__(
        self,
        cards: Sequence[str],
        words: Sequence[str] = (),
        sizes: Mapping[str, int] = SIZES,
        parts: Collection[str] = (),
    ) -> None:
        super().__init__()
        self.cards, self.words = list(cards), list(words)
        self.sizes, self.parts = {**SIZES, **sizes}, sorted(parts)
        # Without `facts`, it sees only what comes before them, as older networks do.
        facts = "facts" in parts
        memory = "memory" in parts
        if memory and not facts:
            raise ValueError("the part memory needs the part facts")
        # It cheats, and sees the answers to `HIDDEN`. Where its memory would be there is nothing.
        peek = "peek" in parts
        if peek and (memory or not facts):
            raise ValueError("the part peek needs the part facts, and goes without memory")
        more = MEMORY * (memory or peek) + len(HIDDEN) * peek
        self.sees = (GLOBALS + THINK * facts + more, OPTION + WEIGH * facts)
        c, o, s, q = (self.sizes[k] for k in ("card", "object", "state", "query"))
        self.identity = nn.Embedding(len(self.cards) + 1, c)
        if "nodes" in parts:
            # A word, the one above it, and the one above that.
            self.word, self.up, self.upper = (
                nn.Embedding(len(self.words) + 1, c) for _ in range(3)
            )
            self.place = nn.Embedding(PLACES, c)
            self.number = nn.Linear(6, c)
            self.mix = nn.Linear(c, c)
            self.plain = nn.Linear(PLAIN, c)
            for e in (self.word, self.up, self.upper, self.place):
                nn.init.normal_(e.weight, std=0.3)
        else:
            self.card = nn.Linear(FEATURES, c)
        self.object1 = nn.Linear(c + OBJECT, self.sizes["object1"])
        self.object2 = nn.Linear(self.sizes["object1"], o)
        if "bonds" in parts:
            self.bonds = nn.Embedding(2 * BONDS * o, o)
            self.players = nn.Embedding(2, o)
            nn.init.normal_(self.bonds.weight, std=0.5 / math.sqrt(o))
            nn.init.normal_(self.players.weight, std=0.3)
        if "even" in parts:
            self.even = nn.LayerNorm(GROUPS * 2 * o)
        self.state1 = nn.Linear(self.sees[0] + GROUPS * 2 * o, s)
        self.state2 = nn.Linear(s, s)
        self.value1 = nn.Linear(s, self.sizes["value"])
        self.value2 = nn.Linear(self.sizes["value"], 1)
        self.query = nn.Linear(s, q)
        self.option = nn.Linear(self.sees[1] + 2 * o, q, bias=False)
        self.taken = nn.Linear(o, q, bias=False)
        if "pair" in parts:
            self.side1, self.side2 = nn.Linear(o, q, bias=False), nn.Linear(o, q, bias=False)
            self.deeper = nn.Linear(q, q)
        if "which" in parts:
            self.which = nn.Linear(c, q, bias=False)
        if "look" in parts:
            w = self.sizes["look"]
            self.ask = nn.Linear(q, w)
            self.keys, self.values = nn.Linear(o, w), nn.Linear(o, w)
            self.told = nn.Linear(w, q)
        if "guess" in parts:
            self.guess = nn.Linear(s, len(HIDDEN))
        self.score = nn.Linear(q, 1)
        # A card begins as nothing but its definition, and all options as about equally good.
        nn.init.zeros_(self.identity.weight)
        for layer in (self.score, self.value2):
            nn.init.normal_(layer.weight, std=0.01)
            nn.init.zeros_(layer.bias)

    def read(self, g: Games) -> tuple[torch.Tensor, torch.Tensor | None]:
        """Each card, and each ability of each card."""
        if "nodes" not in self.parts:
            out: torch.Tensor = self.card(g.card_features)
            return out, None
        word, up, upper, place, above, ten = g.kinds.unbind(1)
        n = ten / 10
        plain = [n == 0, n == 1, n == 2, n < 0, n > 4]
        number = torch.stack([n / 4, *(x.float() for x in plain)], 1)
        x = (
            self.word(word)
            + self.up(up)
            + self.upper(upper)
            + self.place(place)
            + self.place(above)
        )
        x = torch.relu(self.mix(torch.relu(x + self.number(number)))) / 4
        x = x.index_select(0, g.node_kind)
        cards, width = len(g.card_identity), x.shape[1]
        at = g.node_card * ABILITIES + g.node_ability
        abilities = torch.zeros(cards * ABILITIES, width).index_add(0, at, x)
        whole = torch.zeros(cards, width).index_add(0, g.node_card, x)
        return whole + self.plain(g.card_features[:, :PLAIN]), abilities

    def hear(self, g: Games, x: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
        """Objects that have to do with each other tell each other what they are.

        `x` are the distinct objects. Those that hear something become new ones, behind them."""
        n, (rows, width) = len(g.object_row), x.shape
        ends = torch.cat([x, torch.zeros(1, width), self.players.weight])
        row = torch.cat([g.object_row, torch.arange(rows, rows + 3)])
        told = self.bonds.weight.view(2 * BONDS, width, width)
        me, heard = [], []
        for bond in range(BONDS):
            these = (g.link_bond == bond).nonzero()[:, 0]
            a, b = g.link_from[these], g.link_to[these]
            me += [a, b]
            heard.append(ends.index_select(0, row[b]) @ told[2 * bond])
            heard.append(ends.index_select(0, row[a]) @ told[2 * bond + 1])
        who, at = torch.cat(me).unique(return_inverse=True)
        more = torch.zeros(len(who), width).index_add(0, at, torch.cat(heard))
        real = who < n
        who = who[real]
        new = x.index_select(0, row[who]) + torch.relu(more[real])
        now = g.object_row.clone()
        now[who] = torch.arange(rows, rows + len(who))
        return torch.cat([x, new]), now

    def look(self, g: Games, h: torch.Tensor, x: torch.Tensor, row: torch.Tensor) -> torch.Tensor:
        """What each option learns from all objects."""
        steps, w = len(g), self.sizes["look"]
        counts = torch.bincount(g.object_step, minlength=steps)
        place = torch.arange(len(row)) - (counts.cumsum(0) - counts)[g.object_step]
        most = int(counts.max())
        table = torch.zeros(steps, most, 2 * w)
        table = table.index_put(
            (g.object_step, place),
            torch.cat([self.keys(x), self.values(x)], 1).index_select(0, row),
        )
        used = torch.arange(most)[None] < counts[:, None]
        # Options in lines of a few: hardly any step has many.
        wide = 4
        nth = torch.arange(len(h)) - g.first_option()[g.option_step]
        line, of = torch.stack([g.option_step, nth // wide], 1).unique(dim=0, return_inverse=True)
        ask = torch.zeros(len(line), wide, w).index_put((of, nth % wide), self.ask(torch.relu(h)))

        def split(x: torch.Tensor) -> torch.Tensor:
            return x.view(*x.shape[:2], HEADS, -1).transpose(1, 2)

        step = line[:, 0]
        seen = nn.functional.scaled_dot_product_attention(
            split(ask),
            split(table[:, :, :w]).index_select(0, step),
            split(table[:, :, w:]).index_select(0, step),
            attn_mask=used[step][:, None, None, :],
        )
        out: torch.Tensor = self.told(
            seen.transpose(1, 2).reshape(len(line), wide, w)[of, nth % wide]
        )
        return out

    def forward(self, g: Games, forget: float = 0.0) -> tuple[torch.Tensor, torch.Tensor]:
        return self.think(g, forget)[:2]

    def think(
        self, g: Games, forget: float = 0.0
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        """The logarithm of the chance of each option, and for each step, that of the odds to win.

        `forget` is how often a card isn't recognized, so that its definition has to do. The third thing is
        what it makes of the whole situation.
        """
        identity = g.card_identity
        if forget > 0:
            identity = identity * (torch.rand(len(identity)) >= forget)
        card, abilities = self.read(g)
        card = torch.relu(card + self.identity(identity))
        x = torch.cat([card.index_select(0, g.row_card), g.row_about / 4], 1)
        # From here on, `x` are the distinct objects, and `row` which of them each object is.
        x, row = torch.relu(self.object2(torch.relu(self.object1(x)))), g.object_row
        if "bonds" in self.parts:
            x, row = self.hear(g, x)
        steps, width = len(g), x.shape[1]
        counts = torch.bincount(g.object_step, minlength=steps)
        first = torch.cat([torch.zeros(1, dtype=torch.long), counts.cumsum(0)])
        about = g.globals[:, : self.sees[0]]
        seen = Pool.apply(x, about, row, g.object_group, g.object_count / 4, first, GROUPS)
        if "even" in self.parts:
            seen = torch.cat([about, self.even(seen[:, about.shape[1] :])], 1)
        state = torch.relu(self.state1(seen))
        state = torch.relu(self.state2(state))
        value = self.value2(torch.relu(self.value1(state)))[:, 0]
        # The last row stands for "nothing".
        x = torch.cat([x, torch.zeros(1, width)])
        row = torch.cat([row, torch.tensor([len(x) - 1])])
        taken = self.taken(x.index_select(0, row[g.taken]))
        query = self.query(state).index_add(0, g.taken_step, taken)
        a, b = (x.index_select(0, row[i]) for i in (g.option_from, g.option_to))
        h = self.option(torch.cat([g.option_about[:, : self.sees[1]] / 4, a, b], 1))
        h = h + query.index_select(0, g.option_step)
        if "pair" in self.parts:
            h = h + self.side1(a) * self.side2(b)
        if "which" in self.parts and abilities is not None:
            # The 16th kind of option is to use an ability, and its number follows the kinds.
            these = ((g.option_about[:, 15] != 0) & (g.option_from < len(g.object_row))).nonzero()[
                :, 0
            ]
            nth = (g.option_about[these, 46:52] != 0).float().argmax(1)
            of = g.row_card[g.object_row[g.option_from[these]]] * ABILITIES + nth
            h = h.index_add(0, these, self.which(abilities.index_select(0, of)))
        if "look" in self.parts:
            h = h + self.look(g, h, x, row[:-1])
        h = torch.relu(h)
        if "pair" in self.parts:
            h = h + torch.relu(self.deeper(h))
        return log_softmax(self.score(h)[:, 0], g.option_step, steps), value, state

    def save(self, path: Path, about: Mapping[str, Any]) -> None:
        """Written beside its place and then moved there, so that there is never half a network."""
        tensors: list[tuple[str, np.ndarray[Any, Any]]] = []
        for name, t in self.state_dict().items():
            a = t.detach().cpu().numpy().astype("<f4")
            # In Rust, there is a row for each input.
            turned = a.T if a.ndim == 2 and name.split(".")[0] not in TABLES else a
            tensors.append((name, np.ascontiguousarray(turned)))
        head = {
            "tensors": [[n, list(a.shape)] for n, a in tensors],
            "cards": self.cards,
            "words": self.words,
            "about": {**about, "sizes": self.sizes, "parts": self.parts},
        }
        new = path.with_suffix(".new")
        with open(new, "wb") as f:
            f.write(json.dumps(head).encode() + b"\n")
            for _, a in tensors:
                f.write(a.tobytes())
        os.replace(new, path)


def load(path: Path) -> tuple[Net, dict[str, Any]]:
    """A network, and what was written down about it."""
    with open(path, "rb") as f:
        head = json.loads(f.readline())
        numbers: np.ndarray[Any, Any] = np.frombuffer(f.read(), "<f4")
    # The first networks said nothing about parts, and had none.
    about = head["about"]
    net = Net(head["cards"], head.get("words", ()), about["sizes"], about.get("parts", ()))
    state, at = {}, 0
    for name, shape in head["tensors"]:
        size = int(np.prod(shape))
        a = numbers[at : at + size].reshape(shape)
        a = a.T if a.ndim == 2 and name.split(".")[0] not in TABLES else a
        state[name] = torch.from_numpy(a.copy())
        at += size
    net.load_state_dict(state)
    return net, head["about"]


#: What a network can be given later, without playing any differently before it has learned more.
LATER = ("memory", "peek", "guess")


def with_more(old: Net, parts: Collection[str]) -> Net:
    """The same network, with those of `LATER` that are among these `parts`."""
    parts = [p for p in LATER if p in parts and p not in old.parts]
    if not parts:
        return old
    new = Net(old.cards, old.words, old.sizes, [*old.parts, *parts])
    state, at = old.state_dict(), old.sees[0]
    if new.sees[0] > at:
        w = state["state1.weight"]
        nothing = torch.zeros(len(w), new.sees[0] - at)
        state["state1.weight"] = torch.cat([w[:, :at], nothing, w[:, at:]], 1)
    if "guess" in parts:
        state |= {k: v for k, v in new.state_dict().items() if k.startswith("guess.")}
    new.load_state_dict(state)
    return new


def log_softmax(score: torch.Tensor, group: torch.Tensor, groups: int) -> torch.Tensor:
    """Of the options of each step."""
    most = torch.full((groups,), -torch.inf).scatter_reduce(0, group, score.detach(), "amax")
    score = score - most[group]
    total = torch.zeros(groups).index_add(0, group, score.exp())
    return score - total.log()[group]
