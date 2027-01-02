"""Self-play: the plain version of `docs/BOT.md`, 2.3 and 8. Winning is the only reward.

    uv run --group bot python -m mtg_bot.train NAME --purpose "what for" --minutes 10 --decks FOLDER

Each round, the network plays against itself, now and then against an older one, and then makes what went
better than it had expected likelier, but only by so much at a time (PPO).
"""

from __future__ import annotations

import argparse
import copy
import random
import shutil
import time
from collections import deque
from collections.abc import Sequence
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

import torch

from . import games
from .exam import NEVER
from .games import Games
from .net import PARTS, SIZES, Net, load, with_more
from .pool import backwards
from .runs import MOST_MINUTES, Run, run

#: So many rounds of comparisons are collected before any are learned from.
ENOUGH = 10


@dataclass
class Settings:
    decks: str
    #: Of the opponent, if they aren't the same.
    against: str = ""
    #: Plays the other side in every game; itself if it is empty.
    opponent: str = ""
    #: A network to begin with.
    begin: str = ""
    #: In the first rounds, this pilot plays, and the network learns to do the same. `both:80,attacks,blocks,casts,2+0` is the
    #: network itself with a search, which makes its games slow, and `self` the network alone: a control, for it should stay as it is.
    #: The file of another network: a new one, perhaps with other parts, learns to play like it.
    copy: str = ""
    copy_rounds: int = 0
    seed: int = 1
    #: Pairs of games in each round.
    pairs: int = 100
    #: Games end without a winner after so many turns, if it isn't 0.
    turns: int = 0
    epochs: int = 2
    batch: int = 2048
    rate: float = 3e-4
    #: Learn only from this share of the steps: those that went most differently than expected.
    telling: float = 1.0
    #: How far a round may move the choices; the rate follows it.
    move: float = 0.01
    top_rate: float = 1e-3
    #: How strongly it is held to what it was a while ago, and after how many rounds that is taken anew.
    magnet: float = 0.0
    magnet_rounds: int = 25
    clip: float = 0.2
    variety: float = 0.01
    trace: float = 0.95
    forget: float = 0.1
    #: How often a round is played against an older version.
    past: float = 0.2
    #: How often a round is played against one of these `others`: networks and pilots, with semicolons. It learns only from its own side.
    strange: float = 0.0
    others: str = ""
    keep_every: int = 25
    exam_every: int = 25
    exam_pairs: int = 100
    #: Decks for the exams that aren't trained with; the same ones if it is empty.
    exam_decks: str = ""
    #: What a new network has besides the simplest one (`net.PARTS`), with commas. One to `begin` from only gets those of `net.LATER`.
    parts: str = ""
    #: How much guessing the opponent's hand counts, for a network with the part `guess`.
    guessing: float = 0.5
    #: Learn to choose only from comparing answers (`crates/bot/src/compare.rs`), and from the usual games only to judge: in each
    #: round so many games, one of how many decisions, worlds for each answer, turns. For example `120,4,4,2`.
    compare: str = ""
    #: How much a comparison counts, and from how many of the last rounds they are learned from.
    comparing: float = 10.0
    compared_rounds: int = 30
    #: How many times as wide as usual the layers of a new network are.
    wide: float = 1.0


def expected(g: Games, trace: float) -> tuple[torch.Tensor, torch.Tensor]:
    """For each step, how much better it went than expected, and what should have been expected.

    A game says who won only at its end. What is expected at the next step stands for it until then."""
    lists = (g.value.double(), g.result.double(), g.trajectory)
    better = torch.from_numpy(backwards(*(x.numpy() for x in lists), trace)).float()
    return better, better + g.value


def wrong_weights(net: Net, g: Games, most: int = 512) -> float:
    """How far the chances written down are from those of this network: next to nothing, if it played."""
    some = g.pick(torch.linspace(0, len(g) - 1, min(most, len(g))).long())
    with torch.no_grad():
        logs, value = net(some)
    chosen = logs[some.first_option() + some.chosen].exp()
    off = torch.cat([chosen - some.chance, torch.sigmoid(value) - some.value]).abs()
    return float(off.max())


class Compared:
    """Several answers to each of many decisions, and what each is worth."""

    def __init__(self, g: Games, told: list[list[Any]]) -> None:
        # Each answer was written down as if it were a game: its decision, 0, and what it is worth.
        self.g, self.answer = g, g.trajectory // 2
        self.decision = torch.tensor([x[0] for x in told], dtype=torch.long)
        self.worth = torch.tensor([x[2] for x in told], dtype=torch.float32)
        self.decisions = int(self.decision.max()) + 1 if told else 0

    def expected(self, net: Net) -> torch.Tensor:
        """What the player can expect at each decision, if they give each of these answers as often as the network would."""
        logs, _ = net(self.g)
        chosen = logs[self.g.first_option() + self.g.chosen]
        log = torch.zeros(len(self.worth)).index_add(0, self.answer, chosen)
        each = torch.full((self.decisions,), -torch.inf)
        top = each.scatter_reduce(0, self.decision, log.detach(), "amax")
        # Against the likeliest, or all of them could be rounded to 0.
        share = (log - top[self.decision]).exp()
        total = torch.zeros(self.decisions).index_add(0, self.decision, share)
        mine = share / total[self.decision] * self.worth
        return torch.zeros(self.decisions).index_add(0, self.decision, mine)


class Lesson:
    """The steps of a round to learn from, and all that stays the same during the round."""

    def __init__(self, g: Games, s: Settings, before: Net | None) -> None:
        better, target = expected(g, s.trace)
        better = (better - better.mean()) / (better.std() + 1e-6)
        used = better.abs().argsort(descending=True)[: max(1, round(s.telling * len(g)))]
        mine = used.sort().values
        self.g = g if len(mine) == len(g) else g.pick(mine)
        self.s, self.steps = s, len(mine)
        self.better, self.target = better[mine], target[mine].clamp(0, 1)
        self.old = self.g.chance.log()
        #: What the network of a while ago says to each option. It doesn't change, so that once is enough.
        self.then: torch.Tensor | None = None
        if before is not None:
            with torch.no_grad():
                parts = torch.arange(self.steps).split(1024)
                self.then = torch.cat(
                    [before(self.g.pick(x, bool(before.parts)))[0] for x in parts]
                )

    def batch(
        self, net: Net, steps: torch.Tensor, compared: Compared | None = None
    ) -> dict[str, float]:
        """Adds the gradient of these steps."""
        s = self.s
        b = self.g.pick(steps, bool(net.parts))
        logs, value, state = net.think(b, s.forget)
        log = logs[b.first_option() + b.chosen]
        # A copy can be so sure of itself that this would overflow.
        change = (log - self.old[steps]).clamp(-20, 20)
        ratio = change.exp()
        a = self.better[steps]
        gain = torch.min(ratio * a, ratio.clamp(1 - s.clip, 1 + s.clip) * a).mean()
        variety = -(logs.exp() * logs).sum() / len(steps)
        loss = torch.nn.functional.binary_cross_entropy_with_logits(value, self.target[steps])
        total = 0.5 * loss
        if not s.compare:
            total = total - gain - s.variety * variety
        if self.then is not None:
            then = self.then[self.g.options_of(steps)]
            total = total + s.magnet * (logs.exp() * (logs - then)).sum() / len(steps)
        guessed = torch.zeros(())
        if "guess" in net.parts:
            guessed = torch.nn.functional.binary_cross_entropy_with_logits(
                net.guess(state), b.hidden
            )
            total = total + s.guessing * guessed
        total.backward()
        hopes = torch.zeros(())
        if compared is not None and compared.decisions:
            hopes = compared.expected(net).mean()
            (-s.comparing * hopes).backward()
        with torch.no_grad():
            return {
                "hopes": float(hopes),
                "guess_loss": float(guessed),
                "moved": float((ratio - 1 - change).mean()),
                "clipped": float(((ratio - 1).abs() > s.clip).float().mean()),
                "variety": float(variety),
                "value_loss": float(loss),
            }


def learn(
    net: Net,
    how: torch.optim.Optimizer,
    g: Games,
    s: Settings,
    before: Net | None = None,
    compared: Sequence[Compared] = (),
) -> dict[str, float]:
    lesson = Lesson(g, s, before)
    names = ("moved", "variety", "value_loss", "clipped", "guess_loss", "hopes")
    sums = dict.fromkeys(names, 0.0)
    n = 0
    for _ in range(s.epochs):
        for steps in torch.randperm(lesson.steps).split(s.batch):
            if len(steps) < s.batch // 4 and n:
                continue
            how.zero_grad()
            some = compared[int(torch.randint(len(compared), ()))] if compared else None
            told = lesson.batch(net, steps, some)
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            how.step()
            n += 1
            for k in sums:
                sums[k] += told[k]
    return {k: v / n for k, v in sums.items()}


def learn_copy(
    net: Net, how: torch.optim.Optimizer, g: Games, s: Settings, teacher: Net | None = None
) -> dict[str, float]:
    """To do what was done, and to expect what came of it. `alike` is how likely that already is.

    A `teacher` says how likely it finds every option, and to win: more than one choice and one result tell."""
    sums = dict.fromkeys(("alike", "value_loss"), 0.0)
    n = 0
    for steps in torch.randperm(len(g)).split(s.batch):
        b = g.pick(steps)
        logs, value = net(b, s.forget)
        log = logs[b.first_option() + b.chosen]
        choice, target = log.mean(), g.result[steps]
        if teacher is not None:
            with torch.no_grad():
                says, hopes = teacher(b)
            choice, target = (says.exp() * logs).sum() / len(steps), torch.sigmoid(hopes)
        loss = torch.nn.functional.binary_cross_entropy_with_logits(value, target)
        how.zero_grad()
        (0.5 * loss - choice).backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
        how.step()
        n += 1
        sums["alike"] += float(log.detach().exp().mean())
        sums["value_loss"] += float(loss.detach())
    return {k: v / n for k, v in sums.items()}


def exam(net: Path, s: Settings, opponent: str, pairs: int, seed: int) -> dict[str, Any]:
    more: dict[str, Any] = {"against": s.against} if s.against else {}
    if s.turns:
        more["turns"] = str(s.turns)
    return games.play(
        net.parent / "mtg-bot",
        a=net,
        b=opponent,
        decks=s.exam_decks or s.decks,
        pairs=pairs,
        seed=seed,
        **more,
    )


def parts_of(text: str) -> list[str]:
    parts = [p for p in text.split(",") if p]
    if not set(parts) <= set(PARTS):
        raise ValueError(f"{text}: there are only {PARTS}")
    return parts


def new(s: Settings, teacher: Net | None = None) -> Net:
    sizes = {k: round(v * s.wide) for k, v in SIZES.items()}
    if teacher is not None:
        # What is written down has the numbers of its cards and words.
        return Net(teacher.cards, teacher.words, sizes, parts_of(s.parts))
    return Net(cards_in(f"{s.decks},{s.against}"), games.words(), sizes, parts_of(s.parts))


def cards_in(folders: str) -> list[str]:
    files = [f for d in folders.split(",") if d for f in Path(d).glob("*.txt")]
    lines = [x for f in files for x in f.read_text().splitlines() if x.strip()]
    return sorted({x.strip().split(" ", 1)[1].strip() for x in lines})


def train(this: Run, s: Settings, rounds: int = 1_000_000, decisions: int = 0) -> Path:
    """Returns the last network. Stops when the time of the run is over, or after so many decisions if they are given.

    Equal rounds aren't equal runs: with longer games, a round has up to twice as much to learn from.
    """
    if any(f"/{name}/" in f"{s.decks},{s.against}/" for name in NEVER):
        raise ValueError(f"the decks of {NEVER} are for exams only")
    torch.manual_seed(s.seed)
    # More are slower (`docs/BOT.md`, 23).
    torch.set_num_threads(2)
    rng = random.Random(s.seed)
    teacher = load(Path(s.copy))[0] if Path(s.copy).is_file() else None
    if teacher is not None and s.begin:
        raise ValueError("only a new network can learn from another one")
    net = load(Path(s.begin))[0] if s.begin else new(s, teacher)
    if s.begin:
        net = with_more(net, parts_of(s.parts))
    how = torch.optim.Adam(net.parameters(), lr=s.rate, eps=1e-5)
    now, file = this.folder / "net.bin", this.folder / "games.bin"
    # Its own copy, so that the games stay the same if the code changes meanwhile.
    program = this.folder / "mtg-bot"
    shutil.copy2(games.PROGRAM, program)
    old: list[Path] = []
    before_now: Net | None = None
    compared: deque[Compared] = deque(maxlen=s.compared_rounds)
    total = steps = 0
    options: dict[str, object] = {"decks": s.decks, "pairs": s.pairs, "out": file}
    if s.against:
        options["against"] = s.against
    if s.turns:
        options["turns"] = s.turns
    start = time.time()
    for i in range(rounds + 1):
        net.save(now, {"round": i, "games": total, "steps": steps, "run": this.folder.name})
        if i % s.keep_every == 0:
            old.append(this.folder / f"net-{i:05}.bin")
            net.save(old[-1], {"round": i, "games": total, "steps": steps, "run": this.folder.name})
        done = i == rounds or this.is_over() or 0 < decisions <= steps
        if s.exam_every and (i % s.exam_every == 0 or done):
            r = exam(now, s, s.opponent or "heuristic", s.exam_pairs, 1_000_003)
            this.note(
                exam=s.opponent or "heuristic",
                round=i,
                wins=r["wins"],
                margin=r["margin"],
                by_deck=r["by_deck"],
            )
        if done:
            break
        copying = i < s.copy_rounds and bool(s.copy)
        other = str(now) if copying else s.opponent or str(now)
        if not copying and not s.opponent:
            lot = rng.random()
            if lot < s.past:
                other = str(rng.choice(old))
            elif lot < s.past + s.strange:
                other = rng.choice(s.others.split(";"))
        before = time.time()
        record = "ab" if other == str(now) or copying else "a"
        player, more = now, {}
        if copying and teacher is not None:
            player, other = Path(s.copy), s.copy
        elif copying and s.copy != "self":
            more = {"copy": s.copy}
        r = games.play(
            program,
            seconds=3600 if copying and s.copy.startswith("both:") else 300,
            a=player,
            b=other,
            seed=s.seed * 1_000_000 + i,
            record=record,
            **options,
            **more,
        )
        if s.compare and not copying:
            seed = s.seed * 1_000_000 + 500_000 + i
            beside = this.folder / "compared.bin"
            games.compare(program, now, s.decks, s.compare, seed, beside)
            compared.append(Compared(*games.read(beside)))
            beside.unlink()
        played = time.time() - before
        g, _ = games.read(file)
        off = wrong_weights(teacher if copying and teacher is not None else net, g)
        if off > 1e-3:
            raise RuntimeError(
                f"round {i}: these games weren't played by this network ({off:.4f} off)"
            )
        if s.magnet and i % s.magnet_rounds == 0:
            before_now = copy.deepcopy(net)
        if copying:
            told = learn_copy(net, how, g, s, teacher)
        else:
            # A few comparisons, learned from again and again, would only be learned by heart.
            enough = len(compared) >= min(ENOUGH, s.compared_rounds)
            told = learn(net, how, g, s, before_now, compared if enough else ())
        for group in how.param_groups:
            if copying:
                # One that can play already would forget too much.
                group["lr"] = 1e-3 if i + 1 < s.copy_rounds and not s.begin else s.rate
                if teacher is not None:
                    # Smaller and smaller steps in the second half, to end up close to the other one.
                    group["lr"] = max(1e-4, 1e-3 * min(1.0, 2 - 2 * (i + 1) / s.copy_rounds))
                continue
            faster = (
                1.3
                if told["moved"] < s.move / 2
                else 1 / 1.3
                if told["moved"] > s.move * 1.5
                else 1.0
            )
            group["lr"] = min(s.top_rate, max(1e-5, group["lr"] * faster))
        total, steps = total + r["games"], steps + len(g)
        this.note(
            round=i, other="" if other == str(now) else Path(other).name, games=total, steps=steps, wins=r["wins"], turns=r["turns"], endless=r["endless"], huge=r["huge"], broken=r["broken"],
            undecided=r["undecided"], off=off, rate=how.param_groups[0]["lr"],
            playing=round(played, 2), learning=round(time.time() - before - played, 2),
            minutes=round((time.time() - start) / 60, 2), **told,
        )  # fmt: skip
    file.unlink(missing_ok=True)
    return now


def main(args: Sequence[str] | None = None) -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("name")
    ap.add_argument("--purpose", required=True)
    ap.add_argument("--minutes", type=float, required=True)
    ap.add_argument("--rounds", type=int, default=1_000_000)
    ap.add_argument("--decisions", type=int, default=0, help="stop after so many")
    ap.add_argument(
        "--allow-hours", type=float, default=MOST_MINUTES / 60, help="only with the owner's yes"
    )
    for name, default in asdict(Settings("")).items():
        ap.add_argument(f"--{name.replace('_', '-')}", type=type(default), default=default)
    given = vars(ap.parse_args(args))
    s = Settings(**{k: given[k] for k in asdict(Settings(""))})
    games.build()
    allowed = 60 * given["allow_hours"]
    with run(given["name"], given["purpose"], given["minutes"], asdict(s), allowed) as this:
        print(train(this, s, given["rounds"], given["decisions"]))


if __name__ == "__main__":
    main()
