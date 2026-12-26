"""Python types for what the engine tells you and what you tell it.

Players are numbered from 0. Objects (cards, spells, permanents) are identified by
an integer that changes whenever a card moves to another zone.
"""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any, Literal

from . import _native

Json = Any


@dataclass(frozen=True, slots=True)
class Player:
    """A player, where objects could also be meant."""

    number: int


#: Something that can be targeted or dealt damage: an object's id, or a player.
Entity = int | Player


@dataclass(frozen=True, slots=True)
class Side:
    """One of the other things that are printed on a card, from 1: its back face, its Adventure,
    or a half of a split card, the left one first."""

    number: int


Form = Literal["FaceDown", "Bestowed"] | Side


def _entity(j: Json) -> Entity:
    return Player(j["Player"]) if "Player" in j else int(j["Object"])


def _entity_to_json(e: Entity) -> Json:
    return {"Player": e.number} if isinstance(e, Player) else {"Object": e}


# ---- Choices offered in a list ----


@dataclass(frozen=True, slots=True)
class Pass:
    """Pass priority."""


@dataclass(frozen=True, slots=True)
class PlayLand:
    card: int


@dataclass(frozen=True, slots=True)
class PlayBack:
    """Play a double-faced card as a land with its back face up."""

    card: int


@dataclass(frozen=True, slots=True)
class Cast:
    card: int


@dataclass(frozen=True, slots=True)
class Activate:
    """Activate an ability of `source`; `ability` is its position on it."""

    source: int
    ability: int


@dataclass(frozen=True, slots=True)
class Pay:
    """Stop activating mana abilities and pay the cost."""


@dataclass(frozen=True, slots=True)
class Spend:
    """Spend one mana of this type, made by `source`."""

    mana: str
    source: int
    #: Whether its source was snow.
    snow: bool = False
    #: Whether it can be spent only on some things, or something happens when it is
    #: spent.
    special: bool = False


@dataclass(frozen=True, slots=True)
class ChoosePlayer:
    player: int


@dataclass(frozen=True, slots=True)
class ChooseAllModes:
    """Choose all modes of a spell, for the additional cost of its entwine ability."""


@dataclass(frozen=True, slots=True)
class ChooseMode:
    """A mode of a modal spell or ability, by position."""

    index: int


@dataclass(frozen=True, slots=True)
class CastAs:
    """Cast this card as something else than it is: face down with its morph or disguise
    ability, as an Aura with its bestow ability, or as something else that is printed on it."""

    card: int
    form: Form


@dataclass(frozen=True, slots=True)
class Splice:
    """Add the text of this card in the hand to the spell."""

    card: int


@dataclass(frozen=True, slots=True)
class TurnFaceUp:
    """Turn a face-down permanent face up.

    `way` tells apart the costs that allow it: first those of its morph and disguise
    abilities, then its mana cost if it is manifested or cloaked.
    """

    permanent: int
    way: int


@dataclass(frozen=True, slots=True)
class Door:
    """Unlock this half of a Room, 0 for the left one, or lock it if it is unlocked."""

    permanent: int
    half: int


@dataclass(frozen=True, slots=True)
class RollPlanarDie:
    """Roll the planar die for so much generic mana."""

    cost: int


@dataclass(frozen=True, slots=True)
class EndEffect:
    """Pay to end this one of the continuous effects in force, which allows it."""

    index: int


@dataclass(frozen=True, slots=True)
class SpecialAction:
    """Take the special action that this ability of a card allows.

    That is suspending, foretelling, or plotting it, putting a companion into the hand, or
    whatever else the card says can be done without using the stack.
    """

    card: int
    ability: int


@dataclass(frozen=True, slots=True)
class IgnoreEffect:
    """Pay to ignore the effect of this static ability this turn."""

    source: int
    ability: int


@dataclass(frozen=True, slots=True)
class UseOpeningHand:
    """Take the action that this ability of a card in the opening hand allows."""

    source: int
    ability: int


@dataclass(frozen=True, slots=True)
class DoneChoosing:
    """No more modes or optional costs."""


@dataclass(frozen=True, slots=True)
class PayNormalCost:
    """Pay the mana cost, not an alternative cost."""


@dataclass(frozen=True, slots=True)
class PayAlternativeCost:
    """Pay the alternative cost given by the card's ability at this position."""

    ability: int


@dataclass(frozen=True, slots=True)
class CastWith:
    """Pay the alternative cost of the ability at `cost`, casting the card as the ability at
    `by` allows, such as retrace."""

    by: int
    cost: int


@dataclass(frozen=True, slots=True)
class PayOptionalCost:
    """Also pay the optional cost given by the card's ability at this position."""

    ability: int


@dataclass(frozen=True, slots=True)
class PaySymbolWithMana:
    """Pay for a hybrid or Phyrexian symbol with one mana of this type."""

    mana: str


@dataclass(frozen=True, slots=True)
class PaySymbolWithGeneric:
    """Pay for a symbol like {2/R} with this much mana of any type."""

    amount: int


@dataclass(frozen=True, slots=True)
class PaySymbolWithLife:
    """Pay for a Phyrexian symbol with 2 life."""


@dataclass(frozen=True, slots=True)
class PayInstead:
    """Tap or exile this object rather than pay the mana, as for convoke or delve."""

    obj: int


@dataclass(frozen=True, slots=True)
class VoteFor:
    """Vote for this object."""

    obj: int


@dataclass(frozen=True, slots=True)
class PayWith:
    """Pay this one of several things that a cost allows, by position."""

    index: int


@dataclass(frozen=True, slots=True)
class CounterOn:
    """A counter of the `kind`th kind (alphabetically, from 0) of those on `on`."""

    on: int
    kind: int


@dataclass(frozen=True, slots=True)
class PayPart:
    """Pay this part of the cost next: 0 is the mana, and n the nth other part."""

    part: int


@dataclass(frozen=True, slots=True)
class ReduceCost:
    """Apply this cost reduction next: the ability of `source` at that position."""

    source: int
    ability: int


@dataclass(frozen=True, slots=True)
class ApplyReplacement:
    """Apply this replacement or prevention effect of `source` next: the `nth` of those
    that can be applied to the event. If several events are waiting, `on` is the object
    that this one is about."""

    source: int
    nth: int
    on: int | None = None


@dataclass(frozen=True, slots=True)
class UndoMana:
    """Undo a mana ability of this object along with an illegal action."""

    source: int


@dataclass(frozen=True, slots=True)
class KeepMana:
    """Let what a mana ability of this object did stand."""

    source: int


@dataclass(frozen=True, slots=True)
class PutTrigger:
    """Put this source's waiting triggered ability on the stack next."""

    source: int
    waiting: int


@dataclass(frozen=True, slots=True)
class AddMana:
    mana: str


@dataclass(frozen=True, slots=True)
class ChooseWord:
    """A color, or a land or creature type: the word to replace in a text, or the one to
    replace it with."""

    word: str


@dataclass(frozen=True, slots=True)
class ChooseLifeTotal:
    """Have this player get the life total that the player `of` has now."""

    player: int
    of: int


@dataclass(frozen=True, slots=True)
class ChangeTarget:
    """Change this target: of the `part`th mode, for the `target`th instance of
    the word "target", the `nth` one. All count from 0."""

    part: int
    target: int
    nth: int


@dataclass(frozen=True, slots=True)
class ChangeRoll:
    """Do what this ability allows after a roll: add `change` to the result of the `die`th
    die, from 0, or roll it again if `change` is 0. `result` is what it is now."""

    source: int
    ability: int
    die: int
    result: int
    change: int


@dataclass(frozen=True, slots=True)
class RerollDie:
    """Roll the `die`th die again too, from 0, which had this result."""

    die: int
    result: int


@dataclass(frozen=True, slots=True)
class ChooseSticker:
    """Put the `index`th of the player's stickers there, as in `PlayerView.stickers`."""

    index: int


@dataclass(frozen=True, slots=True)
class ChoosePile:
    """Choose one of the two piles in `Observation.piles`, 0 or 1."""

    index: int


Sector = Literal["Alpha", "Beta", "Gamma"]


@dataclass(frozen=True, slots=True)
class ChooseSector:
    """Choose a sector of the battlefield, for a creature or for an effect."""

    sector: Sector


@dataclass(frozen=True, slots=True)
class UsePermission:
    """Play a card because this ability of a permanent, or of the card itself, says you may.

    The ability is a position among those of `source`.
    """

    source: int
    ability: int


Zone = Literal[
    "Library",
    "Hand",
    "Battlefield",
    "Graveyard",
    "Stack",
    "Exile",
    "Command",
    "Attractions",
    "Schemes",
    "Planes",
    "Ante",
    "Outside",
]


@dataclass(frozen=True, slots=True)
class ChooseZone:
    """What would be put into two zones at the same time goes to this one."""

    zone: Zone


Choice = (
    Pass
    | PlayLand
    | PlayBack
    | Cast
    | Activate
    | Pay
    | Spend
    | ChoosePlayer
    | ChooseMode
    | ChooseAllModes
    | IgnoreEffect
    | CastAs
    | Splice
    | EndEffect
    | TurnFaceUp
    | Door
    | RollPlanarDie
    | SpecialAction
    | UseOpeningHand
    | DoneChoosing
    | PayNormalCost
    | PayAlternativeCost
    | CastWith
    | PayOptionalCost
    | PaySymbolWithMana
    | PaySymbolWithGeneric
    | PaySymbolWithLife
    | PayWith
    | VoteFor
    | PayInstead
    | CounterOn
    | PayPart
    | ReduceCost
    | ApplyReplacement
    | UndoMana
    | KeepMana
    | PutTrigger
    | AddMana
    | ChooseWord
    | ChangeTarget
    | ChooseLifeTotal
    | ChangeRoll
    | RerollDie
    | ChooseSticker
    | ChoosePile
    | ChooseSector
    | UsePermission
    | ChooseZone
)


def _choice(j: Json) -> Choice:
    match j:
        case "Pass":
            return Pass()
        case "Pay":
            return Pay()
        case {"PlayLand": o}:
            return PlayLand(o)
        case {"PlayBack": o}:
            return PlayBack(o)
        case {"Cast": o}:
            return Cast(o)
        case {"Activate": {"obj": o, "ability": a}}:
            return Activate(o, a)
        case {"Spend": {"kind": k, "source": s, "snow": snow, "special": special}}:
            return Spend(k, s, snow, special)
        case {"Player": p}:
            return ChoosePlayer(p)
        case {"AfterRoll": {"obj": o, "ability": a, "die": d, "result": r, "change": c}}:
            return ChangeRoll(o, a, d, r, c)
        case {"Reroll": {"die": d, "result": r}}:
            return RerollDie(d, r)
        case {"Sticker": i}:
            return ChooseSticker(i)
        case {"Pile": i}:
            return ChoosePile(i)
        case {"Sector": s}:
            return ChooseSector(s)
        case {"Because": {"obj": o, "ability": i}}:
            return UsePermission(o, i)
        case {"ToZone": z}:
            return ChooseZone(z)
        case {"Mode": i}:
            return ChooseMode(i)
        case "AllModes":
            return ChooseAllModes()
        case "Done":
            return DoneChoosing()
        case "NormalCost":
            return PayNormalCost()
        case {"AlternativeCost": i}:
            return PayAlternativeCost(i)
        case {"CastWith": {"by": by, "cost": cost}}:
            return CastWith(by, cost)
        case {"OptionalCost": i}:
            return PayOptionalCost(i)
        case {"PayMana": m}:
            return PaySymbolWithMana(m)
        case {"PayGeneric": n}:
            return PaySymbolWithGeneric(n)
        case "PayLife":
            return PaySymbolWithLife()
        case {"PayWith": i}:
            return PayWith(i)
        case {"Instead": o}:
            return PayInstead(o)
        case {"Object": o}:
            return VoteFor(o)
        case {"Counter": {"on": o, "kind": k}}:
            return CounterOn(o, k)
        case {"PayPart": i}:
            return PayPart(i)
        case {"Special": {"obj": card, "ability": i}}:
            return SpecialAction(card, i)
        case {"EndEffect": i}:
            return EndEffect(i)
        case {"CastAs": {"card": card, "form": form}}:
            return CastAs(card, Side(form["Side"]) if isinstance(form, dict) else form)
        case {"Splice": card}:
            return Splice(card)
        case {"TurnFaceUp": {"obj": o, "way": i}}:
            return TurnFaceUp(o, i)
        case {"Door": {"obj": o, "half": n}}:
            return Door(o, n)
        case {"RollPlanarDie": {"cost": n}}:
            return RollPlanarDie(n)
        case {"Ignore": {"obj": s, "ability": i}}:
            return IgnoreEffect(s, i)
        case {"OpeningHand": {"obj": s, "ability": i}}:
            return UseOpeningHand(s, i)
        case {"Reduce": {"source": s, "ability": i}}:
            return ReduceCost(s, i)
        case {"Replace": {"source": s, "nth": i, "on": o}}:
            return ApplyReplacement(s, i, o)
        case {"Undo": o}:
            return UndoMana(o)
        case {"Keep": o}:
            return KeepMana(o)
        case {"Trigger": {"source": s, "waiting": i}}:
            return PutTrigger(s, i)
        case {"Mana": m}:
            return AddMana(m)
        case {"Word": {"Color": w} | {"Subtype": w}}:
            return ChooseWord(w)
        case {"LifeTotal": {"player": p, "of": o}}:
            return ChooseLifeTotal(p, o)
        case {"ChangeTarget": {"part": p, "target": t, "nth": n}}:
            return ChangeTarget(p, t, n)
    raise ValueError(f"unknown choice {j!r}")


# ---- Decisions ----


@dataclass(frozen=True, slots=True)
class ChooseOne:
    """Pick one of `options`. Answer with `Choose(index)`.

    `reverses` is the index of an option, if any, that is allowed but makes the
    action under way illegal, so that it is undone.
    """

    options: tuple[Choice, ...]
    reverses: int | None


@dataclass(frozen=True, slots=True)
class ChooseName:
    """Pick one of these card names. Answer with `Choose(index)`. `Decision.next_picks` shows them
    as `ChooseMode(index)`."""

    names: tuple[str, ...]


@dataclass(frozen=True, slots=True)
class AskYesNo:
    """Answer with `YesNo(bool)`."""


@dataclass(frozen=True, slots=True)
class AskNumber:
    """A number from `min` to `max`, such as X. Answer with `Number(n)`."""

    min: int
    max: int


@dataclass(frozen=True, slots=True)
class SelectObjects:
    """Pick from `min` to `max` of these. Answer with `Select(chosen)`."""

    candidates: tuple[Entity, ...]
    min: int
    max: int
    ordered: bool


@dataclass(frozen=True, slots=True)
class GatherObjects:
    """Pick any number of these, worth `total` or more together. Answer with `Select(chosen)`."""

    candidates: tuple[Entity, ...]
    #: What each candidate is worth.
    worth: tuple[int, ...]
    total: int


@dataclass(frozen=True, slots=True)
class Pairs:
    """Which creatures attack or block what, and which of that is legal together.

    Numbers are positions in `pairs`. `Decision.next_picks` and `Decision.allows` take all
    of this into account.
    """

    #: What is possible by itself: a creature, and what it attacks or blocks.
    pairs: tuple[tuple[int, Entity], ...]
    #: Creatures that can be in this many pairs; all others can be in one.
    several: dict[int, int]
    #: At most `n` creatures can be in these pairs: `(pairs, n)`.
    most: tuple[tuple[tuple[int, ...], int], ...]
    #: If any of the first pairs is chosen, at least `n` creatures have to be in the
    #: second ones: `(if_any, of, n)`.
    least: tuple[tuple[tuple[int, ...], tuple[int, ...], int], ...]
    #: Requirements ("attacks if able"): each is obeyed if one of its pairs is chosen.
    wants: tuple[tuple[int, ...], ...]
    #: How many requirements have to be obeyed.
    needed: int
    #: Pairs that something has to be paid for.
    costly: tuple[int, ...]

    @property
    def options(self) -> dict[int, tuple[Entity, ...]]:
        """The choices of each creature by itself."""
        out: dict[int, tuple[Entity, ...]] = {}
        for creature, what in self.pairs:
            out[creature] = (*out.get(creature, ()), what)
        return out


@dataclass(frozen=True, slots=True)
class DeclareAttackers(Pairs):
    """Answer with `Attack({attacker: what it attacks})`, leaving out the rest."""


@dataclass(frozen=True, slots=True)
class DeclareBlockers(Pairs):
    """Answer with `Block({blocker: (attackers)})`, leaving out the rest."""


@dataclass(frozen=True, slots=True)
class DivideAmount:
    """Split `total` among these, at least `min_each` to each. Answer with
    `Divide(amounts)`, in the same order."""

    total: int
    among: tuple[Entity, ...]
    min_each: int
    #: With trample, `(rank, lethal, least)` for each: it can be given any only if all of
    #: lower rank are given `lethal` damage, and must be given `least`. Empty if there is
    #: no such rule.
    ranks: tuple[tuple[int, int, int], ...]
    #: The most that each of them can be given. Empty if there is no such limit.
    most: tuple[int, ...]


Kind = (
    ChooseOne
    | ChooseName
    | AskYesNo
    | AskNumber
    | SelectObjects
    | GatherObjects
    | DeclareAttackers
    | DeclareBlockers
    | DivideAmount
)

Reason = Literal[
    "StartingPlayer",
    "Mulligan",
    "MulliganBottom",
    "OpeningHand",
    "CouldMulligan",
    "HowOften",
    "Priority",
    "ManaAbilities",
    "SpendMana",
    "Attackers",
    "Blockers",
    "CombatDamage",
    "AsUnblocked",
    "AttackWhat",
    "Band",
    "BlockWhat",
    "HandSize",
    "Mode",
    "Splice",
    "WhichCost",
    "WhoAssists",
    "AssistMana",
    "Assist",
    "OptionalCosts",
    "X",
    "HowToPay",
    "Vote",
    "VillainousChoice",
    "Targets",
    "DivideAmongTargets",
    "WhichEvent",
    "TriggerOrder",
    "Enchant",
    "LegendRule",
    "StayTapped",
    "Untap",
    "TimestampOrder",
    "Protector",
    "StandIn",
    "Amount",
    "ReduceBy",
    "ReductionOrder",
    "PaymentOrder",
    "UndoMana",
    "PayCost",
    "ManaColor",
    "Dungeon",
    "Room",
    "OldWord",
    "NewWord",
    "ChooseWord",
    "MergeOver",
    "AfterRoll",
    "Reroll",
    "KeepCoin",
    "StickerOn",
    "WhichSticker",
    "WhereInName",
    "KeepStickers",
    "WhoChooses",
    "Opponent",
    "LifeTotal",
    "OneOfTeam",
    "TeamOrder",
    "DefendingPlayer",
    "Separate",
    "ChoosePile",
    "Permission",
    "WhereTo",
    "AssignSector",
    "May",
    "MayPay",
    "RevealDrawn",
    "Discard",
    "Sacrifice",
    "CastNow",
    "CastAs",
    "Search",
    "ChooseObjects",
    "WhichDoor",
    "NewTargets",
    "CopyOrder",
    "WhichTarget",
    "Companion",
    "Conspiracies",
    "RevealFromDeck",
    "SetAside",
    "CommandZone",
    "GraveyardOrder",
    "PartsOrder",
    "Replacement",
    "WhichDamage",
    "DamageSource",
]


@dataclass(frozen=True, slots=True)
class Decision:
    """A question for a player."""

    #: Whose choice it is under the rules.
    player: int
    #: Who actually makes it; differs if the player is being controlled.
    decider: int
    reason: Reason
    kind: Kind
    #: The object the question is about, if nothing else tells: which of several
    #: Auras entering the battlefield is to enchant something, or which creature assigns
    #: damage.
    about: int | None = None
    _json: str = field(default="", repr=False, compare=False)

    def next_picks(self, picks: Sequence[int] = ()) -> list[Any] | Answer:
        """Build an answer in small steps, all of which lead to a legal one.

        Returns the options for the next step after `picks` (indices into the lists
        returned before), or the finished answer.
        """
        j = json.loads(_native.next_picks(self._json, list(picks)))
        if "Done" in j:
            return answer_from_json(j["Done"])
        options: list[Any] = j["Pick"]
        return options

    def allows(self, answer: Answer) -> bool:
        """Whether this answer is legal."""
        return _native.allows(self._json, answer_to_json(answer))


def _pairs(j: Json) -> Any:
    return (
        tuple((creature, _entity(what)) for creature, what in j["pairs"]),
        dict(j["several"]),
        tuple((tuple(m["pairs"]), m["n"]) for m in j["most"]),
        tuple((tuple(m["if_any"]), tuple(m["of"]), m["n"]) for m in j["least"]),
        tuple(map(tuple, j["wants"])),
        j["needed"],
        tuple(j["costly"]),
    )


def _kind(j: Json) -> Kind:
    match j:
        case "YesNo":
            return AskYesNo()
        case {"Choose": {"options": options, "reverses": reverses}}:
            return ChooseOne(tuple(map(_choice, options)), reverses)
        case {"Name": {"names": names}}:
            return ChooseName(tuple(names))
        case {"Number": k}:
            return AskNumber(k["min"], k["max"])
        case {"Select": k}:
            return SelectObjects(tuple(map(_entity, k["from"])), k["min"], k["max"], k["ordered"])
        case {"Gather": k}:
            return GatherObjects(tuple(map(_entity, k["from"])), tuple(k["worth"]), k["total"])
        case {"Attack": k}:
            return DeclareAttackers(*_pairs(k))
        case {"Block": k}:
            return DeclareBlockers(*_pairs(k))
        case {"Divide": k}:
            ranks = tuple((r["rank"], r["lethal"], r["least"]) for r in k["ranks"])
            among = tuple(map(_entity, k["among"]))
            return DivideAmount(k["total"], among, k["min_each"], ranks, tuple(k["most"]))
    raise ValueError(f"unknown decision {j!r}")


def decision_from_json(j: Json) -> Decision:
    return Decision(
        j["player"], j["decider"], j["reason"], _kind(j["kind"]), j["about"], json.dumps(j)
    )


# ---- Answers ----


@dataclass(frozen=True, slots=True)
class Choose:
    index: int


@dataclass(frozen=True, slots=True)
class YesNo:
    yes: bool


@dataclass(frozen=True, slots=True)
class Number:
    n: int


@dataclass(frozen=True, slots=True)
class Select:
    chosen: tuple[Entity, ...]


@dataclass(frozen=True, slots=True)
class Attack:
    #: What each attacks: players, planeswalkers, or battles.
    attackers: dict[int, Entity]


@dataclass(frozen=True, slots=True)
class Block:
    #: The attackers that each blocks.
    blocks: dict[int, tuple[int, ...]]


@dataclass(frozen=True, slots=True)
class Divide:
    amounts: tuple[int, ...]


Answer = Choose | YesNo | Number | Select | Attack | Block | Divide


def answer_to_json(a: Answer) -> str:
    match a:
        case Choose(x) | YesNo(x) | Number(x):
            value: Json = x
        case Select(v):
            value = list(map(_entity_to_json, v))
        case Divide(amounts):
            value = list(amounts)
        case Attack(d):
            value = [(a, _entity_to_json(what)) for a, what in d.items()]
        case Block(blocks):
            value = [(b, a) for b, attackers in blocks.items() for a in attackers]
    return json.dumps({type(a).__name__: value})


def answer_from_json(j: Json) -> Answer:
    match j:
        case {"Choose": i}:
            return Choose(i)
        case {"YesNo": b}:
            return YesNo(b)
        case {"Number": n}:
            return Number(n)
        case {"Select": v}:
            return Select(tuple(map(_entity, v)))
        case {"Attack": v}:
            return Attack({a: _entity(what) for a, what in v})
        case {"Block": v}:
            blocks: dict[int, tuple[int, ...]] = {}
            for b, a in v:
                blocks[b] = (*blocks.get(b, ()), a)
            return Block(blocks)
        case {"Divide": v}:
            return Divide(tuple(v))
    raise ValueError(f"unknown answer {j!r}")


# ---- Observations ----


@dataclass(frozen=True, slots=True)
class Announced:
    """What everyone was told about a spell or ability on the stack, or about the
    spell that a permanent was."""

    #: The source, for an ability. Its name is empty.
    source: int | None
    #: Positions of the chosen modes.
    modes: tuple[int, ...]
    x: int | None
    #: For each instance of the word "target", in order.
    targets: tuple[tuple[Entity, ...], ...]
    #: Shares of a divided amount, parallel to `targets`.
    divided: tuple[tuple[int, ...], ...]
    #: How often each optional cost, such as "Kicker", is paid. If something else gave the
    #: spell that ability, "@" and which effect that was follow.
    paid: dict[str, int]


@dataclass(frozen=True, slots=True)
class Face:
    """The other side of something face down."""

    name: str
    mana_cost: str | None
    types: frozenset[str]
    subtypes: tuple[str, ...]
    power: int | None
    toughness: int | None


@dataclass(frozen=True, slots=True)
class Card:
    """An object the viewer can see, with its current characteristics."""

    id: int
    name: str
    owner: int
    controller: int | None
    mana_cost: str | None
    colors: frozenset[str]
    supertypes: frozenset[str]
    types: frozenset[str]
    subtypes: tuple[str, ...]
    power: int | None
    toughness: int | None
    loyalty: int | None
    defense: int | None
    #: Of a vanguard: how it changes the starting life total and the hand sizes.
    life_modifier: int
    hand_modifier: int
    tapped: bool
    #: What it is attached to, for Auras.
    attached: Entity | None
    #: The player who protects a battle.
    protector: int | None
    damage: int
    #: Numbers by kind, such as `{"+1/+1": 2}`.
    counters: Mapping[str, int] = field(hash=False)
    #: Results of die rolls stored on it: how many sides each die had, and its result.
    dice: tuple[tuple[int, int], ...]
    #: Whether it is a token rather than a card.
    token: bool
    summoning_sick: bool
    face_down: bool
    #: 0, or which of the other things printed on the card it is now, from 1: its back face, its
    #: Adventure, or a half of a split card, the left one first.
    side: int
    #: Whether a flip card has been flipped.
    flipped: bool
    #: The names of the cards that represent it, if there are several, as for a melded permanent.
    parts: tuple[str, ...]
    #: Whether it is a commander, as far as the viewer can tell.
    commander: bool
    #: The card names chosen for it. Of a conspiracy with hidden agenda that is face down, only its
    #: controller knows them.
    names: tuple[str, ...]
    #: Whether it is prepared: a copy of its prepare spell is in exile, for its controller to cast.
    prepared: bool
    #: The sector it is assigned to while there is a space sculptor.
    sector: Sector | None
    #: Whether the left and the right half of a Room are unlocked.
    unlocked: tuple[bool, bool]
    #: All of a Room or flip card on the battlefield, whatever is locked or flipped.
    whole: Face | None
    #: What it would be face up, if it is face down and the viewer may look at it.
    face: Face | None
    #: Only for spells and abilities on the stack.
    announced: Announced | None


@dataclass(frozen=True, slots=True)
class CommanderView:
    """What everybody knows about a commander."""

    name: str
    #: How often its owner has cast it from the command zone. Each time makes it cost {2} more.
    casts: int
    #: How much combat damage it has dealt to each player. In a Commander game, 21 is too much.
    dealt: tuple[int, ...]


StickerKind = Literal["Name", "Ability", "PowerToughness", "Art"]


@dataclass(frozen=True, slots=True)
class StickerView:
    """A sticker that a player can put on things, or has put on something."""

    #: The name of its sheet.
    sheet: str
    kind: StickerKind
    #: The word on a name sticker.
    word: str | None
    #: What a power and toughness sticker says.
    power: int | None
    toughness: int | None
    #: How many ticket counters it takes to put it on something.
    cost: int
    #: What it is on.
    on: int | None


@dataclass(frozen=True, slots=True)
class PlayerView:
    life: int
    #: Poison, energy, and so on, by kind.
    counters: Mapping[str, int]
    hand_size: int
    library_size: int
    #: How many cards there are in their Attraction deck.
    attraction_deck_size: int
    #: How many cards there are in their scheme deck.
    scheme_deck_size: int
    #: How many cards there are in the planar deck that they use.
    planar_deck_size: int
    #: How often they have paid to roll the planar die this turn, or done so for free.
    planar_rolls: int
    #: The stickers they have access to, which everybody knows.
    stickers: tuple[StickerView, ...]
    #: What they noted while they drafted: for cards with which name, and a number or a word.
    notes: tuple[tuple[str, int | str], ...]
    #: Cards in hand that the viewer knows: all of them, for their own hand.
    hand: tuple[Card, ...]
    #: Known cards in the library by distance from the top.
    library: dict[int, Card]
    #: Oldest first.
    graveyard: tuple[Card, ...]
    #: Cards outside the game that the viewer knows: their own sideboard.
    sideboard: tuple[Card, ...]
    mana: tuple[str, ...]
    #: `None` until the player starts their engines.
    speed: int | None
    #: How often the Ring has tempted them.
    tempted: int
    #: The room of the dungeon in the command zone that they are in.
    room: str | None
    completed: tuple[str, ...]
    #: "CitysBlessing", "EnduringStory".
    designations: frozenset[str]
    lands_played: int
    mulligans: int
    lost: str | None
    #: The names of the cards they had face down when they left the game.
    shown: tuple[str, ...]
    #: Their team, if there are teams.
    team: int | None
    emperor: bool
    #: The players within their range of influence, themselves included.
    reach: tuple[int, ...]
    #: The commanders of their deck, wherever those are.
    commanders: tuple[CommanderView, ...]


@dataclass(frozen=True, slots=True)
class Attacker:
    id: int
    #: `None` if what it attacked has been removed from combat.
    attacks: Entity | None
    #: The defending player for this attacker.
    defender: int
    #: `None` until blockers are declared.
    blocked: bool | None
    blockers: tuple[int, ...]
    #: Those with the same number here are a band.
    band: int | None


@dataclass(frozen=True, slots=True)
class OtherTurn:
    """In a Grand Melee game, a turn that goes on at the same time, or waits to begin."""

    #: The number of its turn marker.
    marker: int
    player: int
    waits: bool
    step: str
    stack: tuple[Card, ...]
    combat: tuple[Attacker, ...]


@dataclass(frozen=True, slots=True)
class Observation:
    """Everything one player is allowed to know."""

    viewer: int
    turn: int
    #: If a team shares its turns, its first player still in the game.
    active: int
    step: str
    #: "Day" or "Night" once it has become one of them.
    time: str | None
    monarch: int | None
    #: Who has the initiative.
    initiative: int | None
    #: The opponent chosen as the defending player this combat (option `attacks="One"`).
    defending: int | None
    players: tuple[PlayerView, ...]
    battlefield: tuple[Card, ...]
    #: Permanents that are phased out, so that nothing sees them.
    phased_out: tuple[Card, ...]
    #: Bottom first; the last resolves next.
    stack: tuple[Card, ...]
    exile: tuple[Card, ...]
    #: The ante zone, if the game is played for ante.
    ante: tuple[Card, ...]
    #: Emblems and dungeons.
    command: tuple[Card, ...]
    combat: tuple[Attacker, ...]
    #: In a Grand Melee game (option `turn_markers=True`), the number of the turn marker
    #: whose turn, stack, and combat these are. Otherwise 0.
    marker: int
    other_turns: tuple[OtherTurn, ...]
    #: Objects players have chosen so far for something that will then happen to all
    #: of them at once. A card the viewer can't identify is left out.
    chosen: tuple[int, ...]
    #: The two piles a player chooses from now, or nothing.
    piles: tuple[tuple[int, ...], ...]
    #: The pending decision, if it is the viewer's.
    decision: Decision | None
    #: If this is a subgame, the game that goes on after it.
    main: Observation | None


def _combat(j: Json) -> tuple[Attacker, ...]:
    return tuple(
        Attacker(
            a["obj"],
            None if a["target"] is None else _entity(a["target"]),
            a["defender"],
            a["blocked"],
            tuple(a["blockers"]),
            a["band"],
        )
        for a in j
    )


def _announced(j: Json) -> Announced:
    return Announced(
        source=j["source"],
        modes=tuple(j["modes"]),
        x=j["x"],
        targets=tuple(tuple(map(_entity, group)) for group in j["targets"]),
        divided=tuple(map(tuple, j["divided"])),
        paid=j["paid"],
    )


def _card(j: Json) -> Card:
    c = j["chars"]
    return Card(
        id=j["id"],
        name=c["name"],
        owner=j["owner"],
        controller=j["controller"],
        mana_cost=c["mana_cost"],
        colors=frozenset(c["colors"]),
        supertypes=frozenset(c["supertypes"]),
        types=frozenset(c["types"]),
        subtypes=tuple(c["subtypes"]),
        power=c["power"],
        toughness=c["toughness"],
        loyalty=c["loyalty"],
        defense=c["defense"],
        life_modifier=c.get("life_modifier", 0),
        hand_modifier=c.get("hand_modifier", 0),
        tapped=j["tapped"],
        attached=j["attached"] and _entity(j["attached"]),
        protector=j["protector"],
        damage=j["damage"],
        counters=j["counters"],
        dice=tuple((sides, result) for sides, result in j.get("dice", ())),
        token=j["token"],
        summoning_sick=j["summoning_sick"],
        face_down=j["face_down"],
        side=j["side"],
        flipped=j["flipped"],
        parts=tuple(j.get("parts", ())),
        commander=j.get("commander", False),
        names=tuple(j.get("names", ())),
        prepared=j["prepared"],
        sector=j.get("sector"),
        unlocked=(bool(j["doors"] & 1), bool(j["doors"] & 2)),
        whole=j["whole"] and _face(j["whole"]),
        face=j["face"] and _face(j["face"]),
        announced=j["announced"] and _announced(j["announced"]),
    )


def _face(c: Json) -> Face:
    return Face(
        name=c["name"],
        mana_cost=c["mana_cost"],
        types=frozenset(c["types"]),
        subtypes=tuple(c["subtypes"]),
        power=c["power"],
        toughness=c["toughness"],
    )


def _cards(j: Json) -> tuple[Card, ...]:
    return tuple(map(_card, j))


def _sticker(j: Json) -> StickerView:
    sticker = j["sticker"]
    kind: StickerKind
    word, power, toughness = None, None, None
    match sticker["what"]:
        case {"Name": word}:
            kind = "Name"
        case {"PowerToughness": [power, toughness]}:
            kind = "PowerToughness"
        case {"Ability": _}:
            kind = "Ability"
        case _:
            kind = "Art"
    return StickerView(
        sheet=sticker["sheet"],
        kind=kind,
        word=word,
        power=power,
        toughness=toughness,
        cost=sticker["cost"],
        on=j["on"],
    )


def _player(j: Json) -> PlayerView:
    return PlayerView(
        life=j["life"],
        counters=j["counters"],
        hand_size=j["hand_size"],
        library_size=j["library_size"],
        attraction_deck_size=j["attraction_deck_size"],
        scheme_deck_size=j.get("scheme_deck_size", 0),
        planar_deck_size=j.get("planar_deck_size", 0),
        planar_rolls=j.get("planar_rolls", 0),
        stickers=tuple(map(_sticker, j["stickers"])),
        notes=tuple((n["card"], *n["noted"].values()) for n in j.get("notes", [])),
        hand=_cards(j["hand"]),
        library={depth: _card(c) for depth, c in j["library"]},
        graveyard=_cards(j["graveyard"]),
        sideboard=_cards(j["sideboard"]),
        mana=tuple(j["mana"]),
        speed=j["speed"],
        tempted=j["tempted"],
        room=j["room"],
        completed=tuple(j["completed"]),
        designations=frozenset(j["designations"]),
        lands_played=j["lands_played"],
        mulligans=j["mulligans"],
        lost=j["lost"],
        shown=tuple(j["shown"]),
        team=j.get("team"),
        emperor=j.get("emperor", False),
        reach=tuple(j["reach"]),
        commanders=tuple(
            CommanderView(c["name"], c["casts"], tuple(c["dealt"])) for c in j.get("commanders", ())
        ),
    )


def observation_from_json(j: Json) -> Observation:
    return Observation(
        viewer=j["viewer"],
        turn=j["turn"],
        active=j["active"],
        step=j["step"],
        time=j["time"],
        monarch=j["monarch"],
        initiative=j["initiative"],
        defending=j["defending"],
        players=tuple(map(_player, j["players"])),
        battlefield=_cards(j["battlefield"]),
        phased_out=_cards(j["phased_out"]),
        stack=_cards(j["stack"]),
        exile=_cards(j["exile"]),
        ante=_cards(j.get("ante", [])),
        command=_cards(j["command"]),
        combat=_combat(j["combat"]),
        marker=j.get("marker", 0),
        other_turns=tuple(
            OtherTurn(
                marker=t["marker"],
                player=t["player"],
                waits=t["waits"],
                step=t["step"],
                stack=_cards(t["stack"]),
                combat=_combat(t["combat"]),
            )
            for t in j.get("other_turns", ())
        ),
        chosen=tuple(j["chosen"]),
        piles=tuple(tuple(p) for p in j["piles"]),
        decision=j["decision"] and decision_from_json(j["decision"]),
        main=j["main"] and observation_from_json(j["main"]),
    )


# ---- Results ----


@dataclass(frozen=True, slots=True)
class Outcome:
    """How a game ended."""

    index: int
    seed: int
    #: Who took the first turn. If a game started from a `Position`, that is who must have, if
    #: everybody has taken their turns in order.
    first: int
    #: Everybody whose turn the first one was: a whole team if it shares its turns.
    began: tuple[int, ...]
    #: Who sat in each seat, in the order of the seats. In the results of `simulate`, players have the
    #: numbers of their decks, and this can be another order if they were seated at random.
    seats: tuple[int, ...]
    #: `None` for a draw or an aborted game, and if a team won.
    winner: int | None
    #: Everybody who won: one player, or all of a team, even those who had lost before.
    winners: tuple[int, ...]
    #: The simulation was cut short, for this reason. Not a draw.
    aborted: str | None
    #: Why each player lost, if they did.
    lost: tuple[str | None, ...]
    life: tuple[int, ...]
    mulligans: tuple[int, ...]
    turns: int
    decisions: int

    @property
    def draw(self) -> bool:
        return not self.winners and self.aborted is None


def outcome_from_json(j: Json) -> Outcome:
    result = j["result"]
    won = isinstance(result, dict)
    winner = result.get("Win") if won else None
    team = result.get("TeamWin", ()) if won else ()
    return Outcome(
        index=j["index"],
        seed=j["seed"],
        first=j["first"],
        began=tuple(j["began"]),
        seats=tuple(j["seats"]),
        winner=winner,
        winners=tuple(team) if winner is None else (winner,),
        aborted=result.get("Aborted") if won else None,
        lost=tuple(j["lost"]),
        life=tuple(j["life"]),
        mulligans=tuple(j["mulligans"]),
        turns=j["turns"],
        decisions=j["decisions"],
    )
