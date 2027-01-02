"""How much do networks know about the opponent's hand, whatever they make of it?

PYTHONPATH=python python -m mtg_bot.known_hand PLAYER NET... --decks FOLDER --pairs 1500

PLAYER plays against itself (it should have the part `memory`, so that the games have all that any network sees). Then, for
each network, which stays as it is, a small reader learns from half of the games to tell from the network's view of the situation
what the opponent holds, and is asked about the other half. Forecasts cost -log of the chance given to the truth: less is better.
"""

from __future__ import annotations

import argparse
import tempfile
from collections.abc import Sequence
from pathlib import Path

import torch
from torch import nn

from . import games
from .net import HIDDEN, load


def cost(says: torch.Tensor, truth: torch.Tensor) -> torch.Tensor:
    """For each game step and question."""
    return nn.functional.binary_cross_entropy_with_logits(says, truth, reduction="none")


def reader(
    x: torch.Tensor, y: torch.Tensor, learn: torch.Tensor, ask: torch.Tensor
) -> torch.Tensor:
    """What it says about the steps to `ask` about. It stops learning when a tenth of the others no longer gains."""
    torch.manual_seed(1)
    mean, std = x[learn].mean(0), x[learn].std(0) + 1e-3
    x = ((x - mean) / std).clamp(-5, 5)
    net = nn.Sequential(nn.Linear(x.shape[1], 64), nn.ReLU(), nn.Linear(64, y.shape[1]))
    how = torch.optim.Adam(net.parameters(), lr=1e-3, weight_decay=1e-5)
    held, learn = learn[: len(learn) // 10], learn[len(learn) // 10 :]
    best, out = float("inf"), torch.zeros(len(ask), y.shape[1])
    for _ in range(20):
        for b in learn[torch.randperm(len(learn))].split(1024):
            how.zero_grad()
            cost(net(x[b]), y[b]).mean().backward()
            how.step()
        with torch.no_grad():
            now = float(cost(net(x[held]), y[held]).mean())
            if now > best - 1e-4:
                break
            best, out = now, net(x[ask])
    return out


def main(args: Sequence[str] | None = None) -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("player", type=Path)
    ap.add_argument("nets", type=Path, nargs="+")
    ap.add_argument("--decks", required=True)
    ap.add_argument("--pairs", type=int, default=1500)
    ap.add_argument("--seed", type=int, default=990)
    given = ap.parse_args(args)
    games.build()
    torch.set_num_threads(4)
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "games.bin"
        options = {"a": given.player, "b": given.player, "record": "ab", "out": file}
        games.play(**options, decks=given.decks, pairs=given.pairs, seed=given.seed)
        g, _ = games.read(file)
    # Of a pair, both games and both sides belong to the same half: they have the same cards.
    pair = g.trajectory // 4
    steps = torch.randperm(len(g), generator=torch.Generator().manual_seed(1))[:400_000]
    learn, ask = steps[pair[steps] % 2 == 0], steps[pair[steps] % 2 == 1]
    y = g.hidden
    print(
        f"{len(learn)} steps to learn from, {len(ask)} to ask about, {pair.unique().numel()} pairs"
    )
    usual = torch.logit(y[learn].mean(0).clamp(1e-4, 1 - 1e-4)).expand(len(ask), -1)
    print(f"{'':44}" + "".join(f"{h:>14}" for h in HIDDEN) + f"{'all':>10}")

    def tell(name: str, says: torch.Tensor) -> torch.Tensor:
        c = cost(says, y[ask])
        print(
            f"{name:44}" + "".join(f"{x:14.4f}" for x in c.mean(0)) + f"{c.mean():10.4f}",
            flush=True,
        )
        return c.mean(1)

    tell("always the average", usual)
    first: torch.Tensor | None = None
    for path in given.nets:
        net, _ = load(path)
        seen = []
        with torch.no_grad():
            for b in torch.arange(len(g)).split(4096):
                seen.append(net.think(g.pick(b, bool(net.parts)))[2])
        each = tell(f"{path.parent.name[-24:]}/{path.stem}", reader(torch.cat(seen), y, learn, ask))
        if first is None:
            first = each
            continue
        # By pairs, since steps of one game aren't independent.
        of = pair[ask].unique(return_inverse=True)[1]
        n = torch.bincount(of)
        gain = torch.zeros(len(n)).index_add(0, of, first - each)
        mean = gain.sum() / n.sum()
        error = (gain - mean * n).pow(2).sum().sqrt() / n.sum()
        print(f"{'':10}better than the first one by {mean:.4f} ±{1.96 * error:.4f}")


if __name__ == "__main__":
    main()
