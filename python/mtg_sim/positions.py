"""Positions to start games from, instead of from shuffled decks."""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any, Literal

if TYPE_CHECKING:
    from . import Deck

#: Where a position can begin: with the beginning of one of these steps.
Start = Literal["Upkeep", "Draw", "PrecombatMain", "BeginCombat", "PostcombatMain", "End"]


@dataclass(frozen=True, slots=True, eq=False)
class Permanent:
    """A card on the battlefield. One that is just a name is untapped, and its controller has
    controlled it since before the turn began.

    `on` is what an Aura or Equipment is attached to: another permanent, or the number of a player::

        bear = Permanent("Runeclaw Bear")
        Side(battlefield=["Plains", bear]), Side(battlefield=[Permanent("Spectra Ward", on=bear)])
    """

    card: str
    tapped: bool = False
    #: It came under its controller's control in this turn (CR 302.6).
    sick: bool = False
    damage: int = 0
    #: For example `{"+1/+1": 2}`. A planeswalker or battle has its printed loyalty or defense unless
    #: `"loyalty"` or `"defense"` is here.
    counters: Mapping[str, int] = field(default_factory=dict)
    #: As if cast face down with morph or disguise, manifested, or cloaked.
    face_down: Literal["Cast", "Manifested", "Cloaked"] | None = None
    #: With its back face up.
    transformed: bool = False
    on: Permanent | int | None = None
    #: One of its owner's commanders. Those that `DeckWithSideboard` names start in the command zone,
    #: so don't name this one there too.
    commander: bool = False

    def __post_init__(self) -> None:
        for kind in self.counters:
            if re.match(r"[+-]", kind) and not re.fullmatch(r"[+-]\d+/[+-]\d+", kind):
                raise ValueError(f"{kind!r} is no kind of counter; did you mean '+1/+1'?")


def _names(cards: Iterable[str]) -> tuple[str, ...]:
    if isinstance(cards, str):
        raise TypeError(f"{cards!r} should be a list of names")
    return tuple(cards)


@dataclass(frozen=True, slots=True)
class Side:
    """What one player has."""

    battlefield: Iterable[Permanent | str] = ()
    #: These cards, and `random_hand` more that each game takes at random from the library. Give an
    #: opponent `random_hand` if you know only how many cards they have.
    hand: Iterable[str] = ()
    random_hand: int = 0
    #: The rest of the deck. It is shuffled. A `DeckWithSideboard` can have more than a library.
    library: Deck = ""
    graveyard: Iterable[str] = ()
    exile: Iterable[str] = ()
    #: Without it, what a game like this starts with.
    life: int | None = None
    #: On the player: `{"poison": 3}`.
    counters: Mapping[str, int] = field(default_factory=dict)
    #: How many lands they have played in this turn.
    lands_played: int = 0

    def __post_init__(self) -> None:
        # Whatever was given can be read again for the next game.
        if isinstance(self.battlefield, str):
            raise TypeError(f"{self.battlefield!r} should be a list")
        object.__setattr__(self, "battlefield", tuple(self.battlefield))
        for zone in ("hand", "graveyard", "exile"):
            object.__setattr__(self, zone, _names(getattr(self, zone)))


@dataclass(frozen=True, slots=True)
class Position:
    """The middle of a game, for `Game` and `simulate`::

        me = Side(["Mountain"] * 3, hand=["Lightning Bolt"], library={"Mountain": 30}, life=4)
        you = Side(["Hill Giant"], random_hand=2, library={"Mountain": 15, "Hill Giant": 15}, life=5)
        print(simulate(Position([me, you]), games=1000, agents="Heuristic").win_rate(0))

    It begins with a step of the turn of the player `active`, before anything triggers in it.

    What can't be there loses its place at once, as the rules say: a creature with toughness 0, or an
    Aura on something it can't enchant. There are no tokens, emblems, or attackers yet, nobody is
    the monarch, and everybody controls what they own unless an Aura says otherwise.
    """

    sides: Sequence[Side]
    active: int = 0
    step: Start = "PrecombatMain"
    #: Turns are counted for all players together, so 5 is the third turn of who went first.
    turn: int = 5

    def __post_init__(self) -> None:
        object.__setattr__(self, "sides", tuple(self.sides))

    def to_json(self) -> dict[str, Any]:
        """What the engine is given, apart from the libraries."""
        return {
            "placed": self._placed(),
            "active": self.active,
            "step": self.step,
            "turn": self.turn,
            "life": [s.life for s in self.sides],
            "counters": [dict(s.counters) for s in self.sides],
            "random_hand": [s.random_hand for s in self.sides],
            "lands_played": [s.lands_played for s in self.sides],
        }

    def _placed(self) -> list[dict[str, Any]]:
        out: list[dict[str, Any]] = []
        where: dict[int, int] = {}
        waiting: list[tuple[int, Permanent]] = []
        for player, side in enumerate(self.sides):
            for p in side.battlefield:
                waiting.append((player, Permanent(p) if isinstance(p, str) else p))
        if len({id(p) for _, p in waiting}) < len(waiting):
            raise ValueError("the same Permanent can't be there twice: make another one")
        # What something is attached to comes first.
        while waiting:
            rest = []
            for player, p in waiting:
                on: dict[str, int] | None = None
                if isinstance(p.on, Permanent):
                    if id(p.on) not in where:
                        rest.append((player, p))
                        continue
                    on = {"Placed": where[id(p.on)]}
                elif p.on is not None:
                    on = {"Player": p.on}
                where[id(p)] = len(out)
                out.append(
                    {
                        "player": player,
                        "zone": "Battlefield",
                        "card": p.card,
                        "tapped": p.tapped,
                        "sick": p.sick,
                        "damage": p.damage,
                        "counters": dict(p.counters),
                        "face_down": p.face_down,
                        "transformed": p.transformed,
                        "on": on,
                        "commander": p.commander,
                    }
                )
            if len(rest) == len(waiting):
                names = [p.card for _, p in rest]
                raise ValueError(f"what {names} are attached to isn't on the battlefield")
            waiting = rest
        for player, side in enumerate(self.sides):
            zones = {"Hand": side.hand, "Graveyard": side.graveyard, "Exile": side.exile}
            for zone, cards in zones.items():
                out += [{"player": player, "zone": zone, "card": c} for c in cards]
        return out
