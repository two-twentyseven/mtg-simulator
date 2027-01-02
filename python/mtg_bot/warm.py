"""A first network, taught by games that were recorded once (`thin.py`), instead of playing new ones each time.

    python -m mtg_bot.warm NAME --updates 800 --minutes 20 [--parts bonds,pair]

It does what the recorded pilot did, and guesses who won. `train --begin runs/.../net.bin` goes on from there.
"""

from __future__ import annotations

import argparse
import math
from collections.abc import Sequence

import torch
from torch.nn import functional as F

from . import games
from .games import Games
from .lab import Batch, Recorded, shuffled
from .net import HIDDEN, Net
from .runs import run
from .train import cards_in, parts_of


def as_games(b: Batch) -> Games:
    nothing = torch.zeros(len(b))
    return Games(
        globals=b.globals,
        chance=nothing,
        value=nothing,
        hidden=torch.zeros(len(b), len(HIDDEN)),
        result=b.win,
        chosen=nothing.long(),
        trajectory=nothing.long(),
        object_step=b.object_step,
        object_row=b.object_row,
        object_group=b.object_group,
        object_count=b.object_count,
        option_step=b.option_step,
        option_about=b.option_about * 4,
        option_from=b.option_from,
        option_to=b.option_to,
        taken_step=b.taken_step,
        taken=b.taken,
        row_card=b.row_card,
        row_about=b.row_about * 4,
        card_identity=b.identity,
        card_features=torch.cat([b.plain, b.words], 1),
        node_card=b.node_card,
        node_ability=b.node_ability,
        node_kind=b.node_kind,
        kinds=b.kinds,
        link_step=torch.zeros_like(b.link_bond),
        link_bond=b.link_bond,
        link_from=b.link_from,
        link_to=b.link_to,
    )


def wrong(net: Net, b: Batch, forget: float) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """How surprised it is by the choices and by the winner, and how likely it finds each choice."""
    logs, value = net(as_games(b), forget)
    # Options that look the same are the same choice.
    chance = torch.zeros(len(b)).index_add(0, b.option_step, logs.exp() * b.right)
    choice = -chance.clamp(min=1e-9).log().mean()
    return choice, F.binary_cross_entropy_with_logits(value, b.win), chance


@torch.no_grad()  # type: ignore[untyped-decorator]
def examine(net: Net, data: Recorded, steps: torch.Tensor) -> dict[str, float]:
    """The same for games that it hasn't learned from: all, and attacks and blocks by themselves."""
    net.eval()
    sums: dict[str, list[float]] = {}
    for some in steps.split(2048):
        b = data.batch(some)
        choice, winner, chance = wrong(net, b, 0.0)
        each = -chance.clamp(min=1e-9).log()
        for name, value, n in [
            ("choice", float(choice), len(b)),
            ("winner", float(winner), len(b)),
            *(
                (kind, float(each[b.about == i].sum()) / max(1, k), k)
                for i, kind in enumerate(("attacks", "blocks", "priority"))
                if (k := int((b.about == i).sum()))
            ),
        ]:
            total = sums.setdefault(name, [0.0, 0.0])
            total[0] += value * n
            total[1] += n
    net.train()
    return {k: x / n for k, (x, n) in sums.items()}


def main(args: Sequence[str] | None = None) -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("name")
    p.add_argument("--updates", type=int, default=800)
    p.add_argument("--minutes", type=float, default=20)
    p.add_argument("--parts", default="", help="as for `train`")
    p.add_argument("--rate", type=float, default=2.5e-3)
    p.add_argument("--forget", type=float, default=0.1)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--decks", default="", help="whose cards it shall know by name")
    p.add_argument("--threads", type=int, default=6)
    p.add_argument("--recording", default="train", help="the name that `thin` gave it")
    s = p.parse_args(args)
    torch.set_num_threads(s.threads)
    torch.manual_seed(s.seed)
    net = Net(cards_in(s.decks), games.words(), parts=parts_of(s.parts))
    how = torch.optim.Adam(net.parameters(), lr=s.rate, eps=1e-5)
    with run(s.name, "a first network from recorded games", s.minutes, vars(s)) as this:
        data = Recorded(s.recording, {w: i + 1 for i, w in enumerate(net.words)}, net.cards)
        # Whole games are kept for the exam: the steps of one have the same winner.
        exam = data.a["trajectory"][data.steps] // 2 % 20 == 0
        batches = shuffled(data.steps[~exam], 2048, s.seed)
        for i in range(s.updates):
            how.param_groups[0]["lr"] = (
                s.rate * min(1, (i + 1) / 50) * (1 + math.cos(math.pi * i / s.updates)) / 2
            )
            choice, winner, _ = wrong(net, data.batch(next(batches)), s.forget)
            how.zero_grad()
            (choice + 0.5 * winner).backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            how.step()
            if i % 50 == 0:
                this.note(update=i, choice=float(choice.detach()), winner=float(winner.detach()))
            if this.is_over():
                break
        this.note(exam=examine(net, data, data.steps[exam][:40_000]))
        net.save(this.folder / "net.bin", {"updates": s.updates, "run": this.folder.name})
        print(this.folder / "net.bin")


if __name__ == "__main__":
    main()
