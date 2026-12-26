"""Magic: The Gathering games for experiments.

Play many games between built-in agents, in parallel::

    from mtg_sim import simulate

    bears = {"Forest": 17, "Runeclaw Bear": 23}
    giants = {"Mountain": 17, "Hill Giant": 23}
    results = simulate([bears, giants], games=1000, seed=1, agents="Heuristic")
    print(results.win_rate(0))

Win rates measure a deck *as it is played by that agent*. Start from a `Position` to ask how often
it wins from there, and use `compare` for two versions of a deck.

Or drive a single game yourself::

    game = Game([bears, giants], seed=1)
    while (decision := game.decision) is not None:
        view = game.observe(decision.decider)
        game.submit(...)  # an Answer that fits `decision.kind`
    print(game.outcome)

The same seed and the same answers always give the same game.
"""

from __future__ import annotations

import json
from collections import Counter
from collections.abc import Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any, Literal

from . import _native, types
from .positions import Permanent, Position, Side
from .results import Comparison, Estimate, Results, mean, paired_difference, share
from .types import Answer, Decision, Observation, Outcome

__all__ = [
    "Agent",
    "Answer",
    "Comparison",
    "Decision",
    "DeckWithSideboard",
    "Estimate",
    "Game",
    "MonteCarlo",
    "Observation",
    "Outcome",
    "Permanent",
    "Position",
    "Results",
    "Side",
    "ante_names",
    "attraction_names",
    "card_names",
    "compare",
    "conspiracy_names",
    "deck_problems",
    "mean",
    "paired_difference",
    "parse_decklist",
    "planar_names",
    "play",
    "random_agent",
    "scheme_names",
    "share",
    "simulate",
    "sticker_sheet_names",
    "team_options",
    "types",
    "vanguard_names",
]


@dataclass(frozen=True, slots=True)
class DeckWithSideboard:
    """A deck, the cards that effects may bring in from outside the game, and perhaps an
    Attraction deck and the names of sticker sheets. An Attraction with certain numbers lit up is
    `Fortune Teller (2 4 6)`. If there are more than three sheets, each game picks three of them
    at random.

    The commanders are cards besides those of `main`. For one that a color has to be chosen for,
    as with The Prismatic Piper, give its name and the color: `("The Prismatic Piper", "Blue")`.

    A vanguard can be used in any game. Only an archenemy has a scheme deck; `team_options` has
    the options for that. Planar decks are for games with the option `planechase`. Conspiracies are
    part of the sideboard: as a game begins, the player chooses which to use.

    `notes` is what was noted during the draft that the cards are from, by the name of the card
    that asked for it: `{"Lurking Automaton": [3], "Regicide": ["Red", "Black", "Green"]}`. Colors,
    creature types, and names of cards are words."""

    main: Mapping[str, int] | str
    sideboard: Mapping[str, int] | str = ""
    attractions: Mapping[str, int] | str = ""
    stickers: Sequence[str] = ()
    commanders: Sequence[str | tuple[str, str]] = ()
    schemes: Mapping[str, int] | str = ""
    vanguard: str | None = None
    planes: Mapping[str, int] | str = ""
    notes: Mapping[str, Sequence[int | str]] = field(default_factory=dict)


#: How many of each card, or lines such as `17 Forest`.
Deck = Mapping[str, int] | str | DeckWithSideboard

#: Chooses an answer for the player it is playing, from what that player can see.
#: `observation.decision` is the question.
Agent = Callable[[Observation], Answer]

#: The players that `simulate` and `Game.suggest` know, which are written in Rust:
#:
#: - "Random" makes any legal choice.
#: - "Heuristic" plays a land each turn, tries out what it could do and takes what leaves it best
#:   off, and attacks and blocks sensibly. It doesn't plan ahead or keep anything back.
#: - "Idle" keeps its hand and passes, which makes it the opponent for goldfishing.
#: - "MonteCarlo" is `MonteCarlo()`: it plays better than "Heuristic" and is far slower.
BUILT_IN_AGENTS = ("Random", "Heuristic", "Idle", "MonteCarlo")


@dataclass(frozen=True, slots=True)
class MonteCarlo:
    """A built-in agent that samples what it can't see and plays many games to the end for each
    decision, with rules of thumb for everybody. It takes the answer that wins the most of them.

    It plays about this many games for a decision: a fixed number, and not for a fixed time, so that
    its answers are the same on any computer."""

    playouts: int = 100


#: A built-in agent: one of the names in `BUILT_IN_AGENTS`, or a `MonteCarlo`.
BuiltIn = str | MonteCarlo


def _agent(agent: BuiltIn) -> Any:
    """As the engine knows it."""
    if agent == "MonteCarlo":
        agent = MonteCarlo()
    if isinstance(agent, MonteCarlo):
        if agent.playouts < 1:
            raise ValueError("MonteCarlo needs at least one playout")
        return {"MonteCarlo": agent.playouts}
    if agent not in BUILT_IN_AGENTS:
        raise ValueError(f"unknown agents {[agent]}; built in are {BUILT_IN_AGENTS}")
    return agent


def card_names() -> list[str]:
    """Names of all cards that can be in a deck or sideboard, except for conspiracies and those
    of `ante_names`.

    A card on which colors are circled as the deck is made has them after its name:
    "Cryptic Spires (W U)" is there, and any other two colors will do as well.
    """
    return _native.card_names()


def ante_names() -> list[str]:
    """Names of the cards that can be in a deck only in games with the option `ante`."""
    return _native.ante_names()


def attraction_names() -> list[str]:
    """Names of all cards that can be in an Attraction deck."""
    return _native.attraction_names()


def conspiracy_names() -> list[str]:
    """Names of all conspiracies, which can be in a sideboard."""
    return _native.names_of("Conspiracy")


def planar_names() -> list[str]:
    """Names of all planes and phenomena, which can be in a planar deck."""
    return _native.names_of("Plane") + _native.names_of("Phenomenon")


def scheme_names() -> list[str]:
    """Names of all cards that can be in a scheme deck."""
    return _native.names_of("Scheme")


def vanguard_names() -> list[str]:
    """Names of all cards that can be a player's vanguard."""
    return _native.names_of("Vanguard")


def sticker_sheet_names() -> list[str]:
    """Names of all sticker sheets."""
    return _native.sticker_sheet_names()


def parse_decklist(text: str) -> dict[str, int]:
    """Read lines such as `17 Forest`. Blank lines and `#` comments are skipped."""
    deck: dict[str, int] = {}
    for raw in text.splitlines():
        line = raw.split("#")[0].strip()
        if not line:
            continue
        count, _, name = line.partition(" ")
        if not count.isdigit() or not name.strip():
            raise ValueError(f"expected a count and a card name, not {raw!r}")
        deck[name.strip()] = deck.get(name.strip(), 0) + int(count)
    return deck


_List = list[tuple[str, int]]
_Leaders = list[tuple[str, str | None]]
_Notes = list[tuple[str, int | None, str | None]]
_Deck = tuple[_List, _List, _List, _List, _List, str | None, list[str], _Leaders, _Notes]


def _decks(decks: Iterable[Deck]) -> list[_Deck]:
    def cards(d: Mapping[str, int] | str) -> _List:
        cards = parse_decklist(d) if isinstance(d, str) else d
        if any(n < 0 for n in cards.values()):
            raise ValueError("a deck can't have a negative number of a card")
        return list(cards.items())

    def one(d: Deck) -> _Deck:
        if isinstance(d, DeckWithSideboard):
            leaders: _Leaders = [(c, None) if isinstance(c, str) else c for c in d.commanders]
            others = cards(d.sideboard), cards(d.attractions), cards(d.schemes), cards(d.planes)
            notes: _Notes = [
                (name, n, None) if isinstance(n, int) else (name, None, n)
                for name, all_of_them in d.notes.items()
                for n in all_of_them
            ]
            return cards(d.main), *others, d.vanguard, list(d.stickers), leaders, notes
        return cards(d), [], [], [], [], None, [], [], []

    return [one(d) for d in decks]


def _config(options: Mapping[str, Any]) -> str:
    config = json.loads(_native.default_config())
    if unknown := options.keys() - config.keys():
        raise TypeError(f"unknown options {sorted(unknown)}; known are {sorted(config)}")
    return json.dumps(config | options)


def _setup(
    start: Sequence[Deck] | Position,
    *,
    alternate_first: bool = False,
    random_seats: bool = False,
    first: int | None = None,
) -> tuple[list[_Deck], str]:
    """The decks, and how they are played, for the engine."""
    at = start if isinstance(start, Position) else None
    if at is not None and first is not None:
        raise ValueError("in a position, somebody has gone first already")
    players = len(start.sides) if isinstance(start, Position) else len(start)
    if first is not None and not 0 <= first < players:
        raise ValueError(f"no player {first}")
    setup = {
        # In a position it is somebody's turn already.
        "alternate_first": alternate_first and at is None,
        "always_first": first,
        "random_seats": random_seats,
        "position": None if at is None else at.to_json(),
    }
    decks = [s.library for s in start.sides] if isinstance(start, Position) else start
    return _decks(decks), json.dumps(setup)


Format = Literal["Constructed", "Limited", "Commander", "Brawl", "CommanderDraft"]
Boosters = Literal["CommanderLegends", "CommanderMasters", "BattleForBaldursGate"]


def deck_problems(
    deck: Deck,
    format: Format,
    *,
    pool: Mapping[str, int] | str = "",
    boosters: Sequence[Boosters] = (),
) -> list[str]:
    """What is wrong with a deck by the rules for making decks (CR 100.2, 100.4, 903.5).

    The list is empty if the deck is fine. Games can be played with any deck; they don't
    ask this. Which cards a format bans or restricts isn't in the rules, so it isn't
    checked.

    For limited play and Commander Draft, `pool` is the player's card pool without basic
    lands that were added. For a Commander Draft, `boosters` names those kinds of draft
    boosters that make a difference for the decks, if any were used.
    """
    [(cards, *_)] = _decks([pool])
    return _native.deck_problems(_decks([deck])[0], format, cards, list(boosters))


def team_options(
    variant: Literal[
        "TeamVsTeam",
        "Emperor",
        "AlternatingTeams",
        "TwoHeadedGiant",
        "Archenemy",
        "ArchenemyCommander",
        "SupervillainRumble",
    ],
    sizes: Sequence[int],
) -> dict[str, Any]:
    """Options for a game between teams of these sizes, as the variant is usually played.

    Players sit in the order of the decks: `Game(decks, **team_options("Emperor", [3, 3]))`
    has the first three as one team, with the second deck for its emperor.

    The archenemy sits first, as in `team_options("Archenemy", [1, 3])`. In a Supervillain
    Rumble everybody is one and plays alone: `team_options("SupervillainRumble", [1, 1, 1])`.
    """
    options: dict[str, Any] = json.loads(_native.team_options(variant, list(sizes)))
    return options


class Game:
    """One game, always waiting for a decision or finished."""

    def __init__(
        self,
        decks: Sequence[Deck] | Position,
        *,
        seed: int = 0,
        first: int | None = None,
        **options: Any,
    ) -> None:
        """Start a game. A deck is a mapping from card names to counts, or a decklist. A `Position`
        starts in the middle of a game.

        `first` is who takes the first turn; by default a random player gets to
        choose. Further options, with their defaults:

        - `commander=None`: "Commander" or "Brawl" for games in which decks have
          commanders
        - `starting_life=None`: 20 unless `commander` or `shared_life` says otherwise
        - `hand_size=7`
        - `attacks="Several"`: whom a player can attack in a multiplayer game: several
          opponents at once, or only "One", chosen as combat begins, or only the
          opponent to the "Left" or to the "Right", or the "Neighbors" on both sides
        - `ranges=[]`: how many seats away each player's range of influence
          reaches. One number counts for everybody; without any it is unlimited
        - `teams=[]`: the number of each player's team, in the order of their seats;
          without any, everybody plays for themselves
        - `emperors=False`: whether each team has an emperor in its middle
        - `deploy_creatures=False`: whether players can give creatures to teammates
        - `shared_turns=False`: whether teammates take their turns together
        - `shared_life=False`: whether teams have one life total and share their
          poison counters
        - `archenemies=[]`: the players who have scheme decks: one against a team of
          all others, or everybody
        - `ante=False`: whether the game is played for ante. The cards of `ante_names` need it.
        - `planechase=None`: "Each" for a game in which each player has a planar deck, or
          "One" if everybody uses the same one: those of all decks together
        - `turn_markers=False`: whether several players take their turns at the same
          time, one for every four players. A Grand Melee game also has `ranges=[1]`
          and `attacks="Left"`

        `team_options` has the options for the usual games between teams.

        - `auto_forced=True`: take choices with one legal answer without asking
        - `ask_graveyard_order=True`: let owners order cards that go to a
          graveyard together
        - `ask_timestamp_order=True`: let players order permanents with continuous
          effects that enter or become attached together
        - `ask_payment_order=False`: ask in which order to pay the parts of a
          cost; otherwise mana goes first and the rest as written.
        - `decision_limit=50000`: abort the game after so many decisions
        - `record_log=False`: keep every decision and event for `log`
        - `record_turns=False`, `record_plays=False`: keep what `simulate` makes tables of
        - `check_invariants=False`: check the engine's internal consistency
        """
        lists, setup = _setup(decks, first=first)
        who = "RandomChooser" if first is None else {"Player": first}
        config = _config(options | {"seed": seed, "first": who})
        self._game = _native.Game(lists, config, setup)

    @classmethod
    def _wrap(cls, native: _native.Game) -> Game:
        game = cls.__new__(cls)
        game._game = native
        return game

    @property
    def decision(self) -> Decision | None:
        """The question to be answered, or `None` once the game is over."""
        d = self._game.decision()
        return None if d is None else types.decision_from_json(json.loads(d))

    def submit(self, answer: Answer) -> None:
        """Answer the decision and continue to the next one.

        Raises `ValueError`, changing nothing, if the answer is illegal.
        """
        self._game.submit(types.answer_to_json(answer))

    def next_picks(self, picks: Sequence[int] = ()) -> list[Any] | Answer:
        """Build an answer in small steps.

        Returns the options for the next step after `picks` (indices into the
        lists returned before), or the finished answer. Useful for decisions
        with very many answers, such as blocks.
        """
        d = self.decision
        if d is None:
            raise ValueError("the game is over")
        return d.next_picks(picks)

    def observe(self, player: int) -> Observation:
        """Everything that player is allowed to know."""
        return types.observation_from_json(json.loads(self._game.observe(player)))

    def suggest(self, agent: BuiltIn = "Random", seed: int = 0) -> Answer:
        """What a built-in agent would answer now, from what its player can see.

        It is a new agent each time, which doesn't remember what it has tried in this turn."""
        name = json.dumps(_agent(agent))
        return types.answer_from_json(json.loads(self._game.suggest(name, seed)))

    def concede(self, player: int) -> None:
        """Give up. The game goes on if at least two others are still in it."""
        self._game.concede(player)

    def copy(self) -> Game:
        """An independent game that would continue identically."""
        return self._wrap(self._game.copy())

    def sample(self, player: int, seed: int) -> Game:
        """A random game that `player` could not tell apart from this one.

        Hidden cards are redistributed uniformly. No conclusions are drawn from
        how the opponent has played.
        """
        return self._wrap(self._game.sample(player, seed))

    def save(self) -> str:
        return self._game.save()

    @classmethod
    def load(cls, saved: str) -> Game:
        return cls._wrap(_native.Game.load(saved))

    @property
    def state_hash(self) -> int:
        """Equal for two games that would continue identically."""
        return self._game.state_hash()

    @property
    def outcome(self) -> Outcome | None:
        """The result, once the game is over."""
        o = self._game.outcome()
        return None if o is None else types.outcome_from_json(json.loads(o))

    @property
    def log(self) -> list[Any]:
        """Raw decisions and events so far, if `record_log` is on."""
        entries: list[Any] = json.loads(self._game.log())
        return entries


def random_agent(seed: int) -> Agent:
    """A random agent in Python, mostly as an example. The built-in one is faster."""
    import random

    rng = random.Random(seed)

    def decide(view: Observation) -> Answer:
        assert view.decision is not None
        match view.decision.kind:
            case types.ChooseOne(options, _):
                return types.Choose(rng.randrange(len(options)))
            case types.ChooseName(names):
                return types.Choose(rng.randrange(len(names)))
            case types.AskYesNo():
                return types.YesNo(rng.random() < 0.5)
            case types.AskNumber(low, high):
                return types.Number(rng.randint(low, high))
            case types.SelectObjects(candidates, low, high, _):
                return types.Select(tuple(rng.sample(candidates, rng.randint(low, high))))
            case (
                types.DeclareAttackers()
                | types.DeclareBlockers()
                | types.DivideAmount()
                | types.GatherObjects()
            ):
                # Not all combinations are legal, so go step by step.
                picks: list[int] = []
                while isinstance(step := view.decision.next_picks(picks), list):
                    picks.append(rng.randrange(len(step)))
                return step

    return decide


def play(game: Game, agents: Sequence[Agent]) -> Outcome:
    """Play a game to the end with Python agents, one per player."""
    while (d := game.decision) is not None:
        game.submit(agents[d.decider](game.observe(d.decider)))
    assert game.outcome is not None
    return game.outcome


#: What `simulate` can keep of each game besides its outcome.
Record = Literal["turns", "plays", "log"]


def simulate(
    decks: Sequence[Deck] | Position,
    *,
    games: int,
    seed: int = 0,
    agents: Sequence[BuiltIn] | BuiltIn = "Random",
    alternate_first: bool = True,
    first: int | None = None,
    random_seats: bool = False,
    record: Iterable[Record] = (),
    threads: int | None = None,
    check: int = 0,
    **options: Any,
) -> Results:
    """Play many games between built-in agents, in parallel and without the GIL.

    Each game begins with these decks, or from a `Position`. Game number `i` depends only on `seed`
    and `i`, not on the number of threads.

    - `agents`: one for everybody, or one for each deck. See `BUILT_IN_AGENTS`.
    - `alternate_first`: the players take turns going first: number 0 in the first game, 1 in the
      second, and so on. Otherwise a random player's agent chooses.
    - `first`: this player goes first in every game.
    - `random_seats`: in each game, players sit in a random order (CR 806.3, 807.3). It matters with
      more than two of them. The results still number them like the decks.
    - `record`: keep the state of each player at the end of each "turn", all "plays", or the whole
      "log" of decisions and events, for the tables of `Results`.
    - `check=n` verifies the engine's promises (replay, saving, hidden information, and so on) at
      about one decision in `n`, raising `ValueError` at the first violation.

    Options are as for `Game`.

    Win rates measure decks *as played by these agents*. A weak agent makes cards that need skill
    look worse than they are.
    """
    return _simulate(
        decks,
        games=games,
        seed=seed,
        agents=agents,
        alternate_first=alternate_first,
        first=first,
        random_seats=random_seats,
        record=record,
        threads=threads,
        check=check,
        options=options,
    )


def _simulate(
    decks: Sequence[Deck] | Position,
    *,
    games: int,
    seed: int,
    agents: Sequence[BuiltIn] | BuiltIn,
    alternate_first: bool = True,
    first: int | None = None,
    random_seats: bool = False,
    record: Iterable[Record] = (),
    threads: int | None,
    check: int = 0,
    options: Mapping[str, Any],
    lists: list[_Deck] | None = None,
) -> Results:
    if games < 0:
        raise ValueError("there can't be a negative number of games")
    as_given, setup = _setup(
        decks, alternate_first=alternate_first, random_seats=random_seats, first=first
    )
    lists = lists or as_given
    if isinstance(agents, str | MonteCarlo):
        agents = [agents] * len(lists)
    who = json.dumps([_agent(a) for a in agents])
    kinds = [record] if isinstance(record, str) else list(record)
    if odd := set(kinds) - {"turns", "plays", "log"}:
        raise ValueError(f"can't record {sorted(odd)}")
    if misplaced := {"record_turns", "record_plays", "record_log"} & options.keys():
        raise TypeError(f"use record=... instead of {sorted(misplaced)}")
    config = _config(dict(options) | {f"record_{kind}": True for kind in kinds})
    out = json.loads(_native.play_many(lists, who, config, setup, games, seed, threads, check))
    keys = {"turns": "turn_ends", "plays": "plays", "log": "log"}
    kept = tuple({keys[kind]: j.get(keys[kind], []) for kind in kinds} for j in out)
    return Results(tuple(types.outcome_from_json(j) for j in out), kept)


def compare(
    old: Deck,
    new: Deck,
    against: Deck | Sequence[Deck],
    *,
    games: int,
    seed: int = 0,
    agents: Sequence[BuiltIn] | BuiltIn = "Heuristic",
    random_seats: bool = False,
    confidence: float = 0.95,
    threads: int | None = None,
    **options: Any,
) -> Comparison:
    """How much more often `new` wins than `old`, against the same other decks.

    Both versions play the same `games`: with the same shuffles, coins, and so on, and with the same
    player going first, who is another one in the next game. A card that both have is in the same
    place of the library in both games, as long as the versions have the same number of cards. Much
    of the luck is the same for both that way, and what is left of the difference says more about the
    decks, so that fewer games are needed than for two separate series. This helps the most if the
    versions differ in few cards.

    `games` is how many each version plays. It is rounded up so that everybody goes first equally
    often. `agents` can be one for each deck, that of the versions first. Pairs of which a game was cut
    short don't count.
    """
    others: list[Deck] = (
        [against] if isinstance(against, str | Mapping | DeckWithSideboard) else list(against)
    )
    size = 1 + len(others)
    games = -(-games // size) * size
    versions = _aligned(*_decks([old, new]))
    rest = _decks(others)

    def series(version: _Deck) -> Results:
        return _simulate(
            [old, *others],
            games=games,
            seed=seed,
            agents=agents,
            random_seats=random_seats,
            threads=threads,
            options=options,
            lists=[version, *rest],
        )

    before, after = (series(v) for v in versions)
    pairs = zip(before, after, strict=True)
    whole = [(a, b) for a, b in pairs if a.aborted is None and b.aborted is None]
    better = sum(0 in b.winners and 0 not in a.winners for a, b in whole)
    worse = sum(0 in a.winners and 0 not in b.winners for a, b in whole)
    return Comparison(
        old=before,
        new=after,
        difference=paired_difference(better, worse, len(whole), confidence),
        old_rate=before.win_rate(0, confidence=confidence),
        new_rate=after.win_rate(0, confidence=confidence),
    )


def _aligned(a: _Deck, b: _Deck) -> tuple[_Deck, _Deck]:
    """The same two decks, with the cards they have in common first, in the same order."""
    counts = [Counter[str](), Counter[str]()]
    for count, deck in zip(counts, (a, b), strict=True):
        for name, n in deck[0]:
            count[name] += n
    common = counts[0] & counts[1]

    def ordered(deck: _Deck, count: Counter[str]) -> _Deck:
        return [*common.items(), *(count - common).items()], *deck[1:]

    return ordered(a, counts[0]), ordered(b, counts[1])
