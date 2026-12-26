"""What many games have shown: tables, and estimates with confidence intervals."""

from __future__ import annotations

import math
from collections.abc import Callable, Iterable, Iterator, Sequence
from dataclasses import dataclass
from statistics import NormalDist, fmean, stdev
from typing import TYPE_CHECKING, Any, Literal, overload

from .types import Outcome

if TYPE_CHECKING:
    import pandas

#: Columns of the same length, by name: `pandas.DataFrame(table)` makes a frame of it.
Table = dict[str, list[Any]]


@dataclass(frozen=True, slots=True)
class Estimate:
    """A value, and the interval that would contain the true one in `confidence` of all such
    experiments."""

    value: float
    low: float
    high: float
    #: How many games, or pairs of games, it is based on.
    n: int
    confidence: float = 0.95
    #: Whether it is a share of something, to be shown as a percentage.
    share: bool = True

    def __str__(self) -> str:
        def show(x: float) -> str:
            return f"{100 * x:.1f}%" if self.share else f"{x:.2f}"

        level = f"{100 * self.confidence:g}%"
        return f"{show(self.value)} ({level} CI {show(self.low)} to {show(self.high)}, n={self.n})"

    def __contains__(self, x: float) -> bool:
        return self.low <= x <= self.high


def share(successes: int, n: int, confidence: float = 0.95) -> Estimate:
    """An estimate of a probability, with the interval of Wilson. It is good for few games too, and
    if something has happened never or always."""
    if n == 0:
        return Estimate(math.nan, 0.0, 1.0, 0, confidence)
    z = _normal(confidence)
    p = successes / n
    middle = (p + z * z / (2 * n)) / (1 + z * z / n)
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / (1 + z * z / n)
    # Rounding must not leave the value itself outside.
    low, high = min(p, middle - half), max(p, middle + half)
    return Estimate(p, max(0.0, low), min(1.0, high), n, confidence)


def mean(values: Iterable[float], confidence: float = 0.95, *, share: bool = False) -> Estimate:
    """An estimate of an average, with the interval of Student."""
    all_of_them = [float(v) for v in values]
    n = len(all_of_them)
    if n == 0:
        return Estimate(math.nan, -math.inf, math.inf, 0, confidence, share)
    value = fmean(all_of_them)
    if n == 1:
        return Estimate(value, -math.inf, math.inf, 1, confidence, share)
    half = _student(confidence, n - 1) * stdev(all_of_them) / math.sqrt(n)
    return Estimate(value, value - half, value + half, n, confidence, share)


def _normal(confidence: float) -> float:
    if not 0 < confidence < 1:
        raise ValueError("a confidence is between 0 and 1")
    return NormalDist().inv_cdf((1 + confidence) / 2)


def _student(confidence: float, freedom: int) -> float:
    """How many standard errors away the end of the interval is."""
    z = _normal(confidence)
    if freedom > 200:
        # The first terms of the expansion of Cornish and Fisher, which are enough for so many.
        return z + (z**3 + z) / (4 * freedom) + (5 * z**5 + 16 * z**3 + 3 * z) / (96 * freedom**2)
    # With t = sqrt(freedom) * tan(angle), the chance of being within the angle is the integral of a
    # power of the cosine, which has a sum for each number of degrees of freedom.
    low, high = 0.0, math.pi / 2
    for _ in range(60):
        middle = (low + high) / 2
        low, high = (middle, high) if _within(middle, freedom) < confidence else (low, middle)
    return math.sqrt(freedom) * math.tan(low)


def _within(angle: float, freedom: int) -> float:
    sin, cos = math.sin(angle), math.cos(angle)
    term, total = (cos, 0.0) if freedom % 2 else (1.0, 0.0)
    for k in range(3 if freedom % 2 else 2, freedom + 1, 2):
        total += term
        term *= cos * cos * (k - 1) / k
    return 2 / math.pi * (angle + sin * total) if freedom % 2 else sin * total


def paired_difference(better: int, worse: int, n: int, confidence: float = 0.95) -> Estimate:
    """How much larger a share has become, if of `n` pairs this many have changed for the better and
    for the worse. The interval is that of Bonett and Price, which is good for few changes too."""
    if n == 0:
        return Estimate(math.nan, -1.0, 1.0, 0, confidence)
    value = (better - worse) / n
    p, q = (better + 1) / (n + 2), (worse + 1) / (n + 2)
    half = _normal(confidence) * math.sqrt((p + q - (p - q) ** 2) / (n + 2))
    low, high = min(value, p - q - half), max(value, p - q + half)
    return Estimate(value, max(-1.0, low), min(1.0, high), n, confidence)


@dataclass(frozen=True, slots=True, repr=False)
class Results(Sequence[Outcome]):
    """The outcomes of a series of games, in order, and what was recorded of them.

    Players have the numbers of their decks everywhere here, also if they were seated at random.
    `games`, `turns`, `plays`, and `events` are tables: `pandas.DataFrame(results.turns)`, or
    `results.to_frame("turns")` for short.
    """

    outcomes: tuple[Outcome, ...]
    #: As the engine gives it, for each game: what `simulate(..., record=...)` asked for.
    recorded: tuple[dict[str, Any], ...] = ()

    @overload
    def __getitem__(self, i: int) -> Outcome: ...
    @overload
    def __getitem__(self, i: slice) -> Results: ...
    def __getitem__(self, i: int | slice) -> Outcome | Results:
        if isinstance(i, slice):
            return Results(self.outcomes[i], self.recorded[i])
        return self.outcomes[i]

    def __len__(self) -> int:
        return len(self.outcomes)

    def __iter__(self) -> Iterator[Outcome]:
        return iter(self.outcomes)

    def __repr__(self) -> str:
        return f"<Results of {len(self)} games>"

    @property
    def players(self) -> int:
        return len(self.outcomes[0].life) if self.outcomes else 0

    # ---- Estimates ----

    def rate(self, condition: Callable[[Outcome], bool], confidence: float = 0.95) -> Estimate:
        """In what share of the games this is so. Games that were cut short don't count."""
        whole = [g for g in self.outcomes if g.aborted is None]
        return share(sum(bool(condition(g)) for g in whole), len(whole), confidence)

    def mean(self, value: Callable[[Outcome], float], confidence: float = 0.95) -> Estimate:
        """The average of a number, such as `lambda game: game.turns`. Games that were cut short
        don't count."""
        return mean((value(g) for g in self.outcomes if g.aborted is None), confidence)

    def win_rate(
        self, player: int = 0, *, first: bool | None = None, confidence: float = 0.95
    ) -> Estimate:
        """How often a player wins, alone or with their team. A draw isn't a win.

        With `first`, only of the games in which they went first (`True`) or didn't (`False`). All of
        a team that shares its turns go first together.
        This measures a deck as it is played by the agent that has played it.
        """
        some = [g for g in self.outcomes if first is None or (player in g.began) == first]
        return Results(tuple(some)).rate(lambda g: player in g.winners, confidence)

    def first_player_wins(self, confidence: float = 0.95) -> Estimate:
        """How often whoever goes first wins. That is the advantage of going first only if everybody
        goes first equally often, as with `alternate_first`."""
        return self.rate(lambda g: any(p in g.winners for p in g.began), confidence)

    # ---- Tables ----

    @property
    def games(self) -> Table:
        """One row for each game. What there is for each player has the number of the player at the
        end: `won_0`, `life_0`, `mulligans_0`, `lost_0` (why), and so on."""
        gs = self.outcomes
        table: Table = {
            "game": [g.index for g in gs],
            "seed": [g.seed for g in gs],
            "first": [g.first for g in gs],
            "winner": [g.winner for g in gs],
            "draw": [g.draw for g in gs],
            "aborted": [g.aborted for g in gs],
            "turns": [g.turns for g in gs],
            "decisions": [g.decisions for g in gs],
        }
        for p in range(self.players):
            table[f"won_{p}"] = [p in g.winners for g in gs]
            table[f"life_{p}"] = [g.life[p] for g in gs]
            table[f"mulligans_{p}"] = [g.mulligans[p] for g in gs]
            table[f"lost_{p}"] = [g.lost[p] for g in gs]
        return table

    @property
    def turns(self) -> Table:
        """One row for each player at the end of each turn, and at the end of the game: what they
        have, and what they have done in that turn. Needs `record=["turns"]`.

        `turn` counts the turns of all players, and `own_turn` those of this one since the game or the
        position began. If a card restarts the game, both start again, and `restarts` says how often
        that has happened."""
        about = ["game", "restarts", "turn", "active", "player"]
        table: Table = {name: [] for name in [*about, *_THEN]}
        for g, recorded in self._recorded("turns", "turn_ends"):
            for t in recorded:
                for p, then in enumerate(t["players"]):
                    row = (g.index, t["restarts"], t["turn"], t["active"], p)
                    for name, x in zip(about, row, strict=True):
                        table[name].append(x)
                    for name in _THEN:
                        table[name].append(then[name])
        return table

    @property
    def plays(self) -> Table:
        """One row for each land that was played ("Land"), spell that was cast ("Spell"), and ability
        that was activated ("Ability", without mana abilities). Needs `record=["plays"]`.

        `own_turn` counts only the turns of that player."""
        columns = ["restarts", "turn", "step", "player", "own_turn", "what", "card", "mana_spent"]
        table: Table = {name: [] for name in ["game", *columns]}
        for g, recorded in self._recorded("plays", "plays"):
            for play in recorded:
                table["game"].append(g.index)
                for name in columns:
                    table[name].append(play[name])
        return table

    @property
    def events(self) -> Table:
        """One row for each decision and event, in order: `kind` is its name, and `data` all about it
        as the engine has it. Those with the same `batch` happened at once. Needs `record=["log"]`.

        Unlike elsewhere, players have the numbers of their seats in `data`."""
        table: Table = {"game": [], "batch": [], "kind": [], "data": []}
        for g, recorded in self._recorded("log", "log"):
            for batch, entry in enumerate(recorded):
                [(kind, data)] = entry.items()
                for e in data if kind == "Events" else [{kind: data}]:
                    [(name, about)] = e.items() if isinstance(e, dict) else [(e, None)]
                    table["game"].append(g.index)
                    table["batch"].append(batch)
                    table["kind"].append(name)
                    table["data"].append(about)
        return table

    def to_frame(
        self, table: Literal["games", "turns", "plays", "events"] = "games"
    ) -> pandas.DataFrame:
        """One of the tables as a frame. Needs pandas, which this package doesn't install unless
        asked for: `mtg-sim[pandas]`."""
        import pandas

        return pandas.DataFrame(getattr(self, table))

    def _recorded(self, what: str, key: str) -> Iterator[tuple[Outcome, list[Any]]]:
        if self.outcomes and not any(key in r for r in self.recorded):
            raise ValueError(f'this wasn\'t recorded: use simulate(..., record=["{what}"])')
        for g, r in zip(self.outcomes, self.recorded, strict=True):
            yield g, r.get(key, [])


#: What is known of a player at the end of a turn.
_THEN = [
    "own_turn",
    "life",
    "hand",
    "library",
    "graveyard",
    "lands",
    "creatures",
    "power",
    "others",
    "drawn",
    "lands_played",
    "spells",
    "mana_spent",
]


@dataclass(frozen=True, slots=True)
class Comparison:
    """How two versions of a deck did in the same games."""

    old: Results
    new: Results
    #: How much more often the new version wins, from the differences within pairs of games.
    difference: Estimate
    old_rate: Estimate
    new_rate: Estimate

    def __str__(self) -> str:
        d = self.difference
        return (
            f"old {self.old_rate}\nnew {self.new_rate}\n"
            f"difference {100 * d.value:+.1f} percentage points "
            f"({100 * d.confidence:g}% CI {100 * d.low:+.1f} to {100 * d.high:+.1f}, "
            f"n={d.n} pairs)"
        )
