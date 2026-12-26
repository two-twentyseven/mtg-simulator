//! Choices the engine needs from players, as data.

use crate::{
    pairing::{Pair, Pairing},
    state::{AbortReason, Game, GameResult, LogEntry, Zone},
    types::{Entity, ManaType, ObjId, PlayerId, Sector},
    words::Word,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Why a choice is being made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Reason {
    /// Who takes the first turn. [CR 103.1]
    StartingPlayer,
    /// Yes to take a mulligan, no to keep. [CR 103.5]
    Mulligan,
    /// Cards to put on the bottom, highest first. [CR 103.5]
    MulliganBottom,
    /// Which card in the opening hand to take an action with next. [CR 103.6]
    OpeningHand,
    /// Something they may do instead of saying whether they take a mulligan. [CR 103.5b]
    CouldMulligan,
    /// How many times to pay a cost. [CR 603.12a]
    HowOften,
    /// Take an action or pass. [CR 117.1]
    Priority,
    /// Activate mana abilities before paying. [CR 601.2g]
    ManaAbilities,
    /// Which mana to spend on a generic cost. [CR 601.2h]
    SpendMana,
    Attackers,
    Blockers,
    /// The order in which copies with different targets go on the stack. [CR 707.10d]
    CopyOrder,
    /// Divide combat damage among blockers. [CR 510.1c]
    CombatDamage,
    /// What something that an effect has attack or block attacks or blocks.
    AttackWhat,
    /// Whom this attacking creature is banded with, one after the other. [CR 508.1e]
    Band,
    BlockWhat,
    /// Whether a blocked creature assigns its damage as though it weren't.
    AsUnblocked,
    /// Discard to maximum hand size. [CR 514.1]
    HandSize,
    /// Which mode to choose next, or done. [CR 601.2b, 700.2]
    Mode,
    /// What to vote for. [CR 701.38a]
    Vote,
    /// [CR 701.55a]
    VillainousChoice,
    /// Which card to splice onto the spell next, or done. [CR 601.2b, 702.47b]
    Splice,
    /// Which of several alternative costs to pay. [CR 118.9a]
    WhichCost,
    /// Which other player may help to pay for a spell, or done. [CR 702.132a]
    WhoAssists,
    /// Whether to activate a mana ability to help another player, or done. [CR 702.132a]
    AssistMana,
    /// Which mana to pay for another player's spell, one at a time, or done. [CR 702.132a]
    Assist,
    /// Additional costs to pay as well, one at a time. [CR 118.8a]
    OptionalCosts,
    /// The value of X. [CR 107.3a, 601.2b]
    X,
    /// How to pay for a hybrid or Phyrexian mana symbol. [CR 118.13]
    HowToPay,
    /// Targets for one instance of the word "target". [CR 601.2c]
    Targets,
    /// Divide an amount among targets. [CR 601.2d]
    DivideAmongTargets,
    /// Which of several simultaneous events a delayed ability triggers from.
    /// [CR 603.7b]
    WhichEvent,
    /// Which of a player's triggered abilities goes on the stack next. [CR 603.3b, 405.3]
    TriggerOrder,
    /// What this Aura, entering the battlefield, will enchant. [CR 303.4f]
    Enchant,
    /// Which of several legendary permanents to keep. [CR 704.5j]
    LegendRule,
    /// Which player protects a battle. [CR 310.9a]
    Protector,
    /// A number, such as "any number of" counters. [CR 107.1c]
    Amount,
    /// Which half of a hybrid mana symbol a cost is reduced by: the options are those for paying
    /// such a symbol. [CR 118.7e]
    ReduceBy,
    /// Which cost reduction to apply next. [CR 601.2f]
    ReductionOrder,
    /// Which part of a cost to pay next. [CR 601.2h]
    PaymentOrder,
    /// Whether to undo a mana ability as well when something turned out to be
    /// illegal. [CR 734.1]
    UndoMana,
    /// Cards or permanents to pay a cost with. [CR 118.3]
    PayCost,
    /// Who makes a choice instead of a player who has left the game. [CR 800.4g]
    StandIn,
    /// Which mana to add. [CR 106.1]
    ManaColor,
    /// Which dungeon to enter: a `Kind::Name`. [CR 701.49a]
    Dungeon,
    /// Which room of the dungeon to go to next: a `Kind::Name`. [CR 309.5a]
    Room,
    /// Which word to replace in a text, and by which. [CR 612.1]
    OldWord,
    NewWord,
    /// A color, a type, or another word. [CR 607.2d]
    ChooseWord,
    /// Whether to put a mutating creature spell on top of the creature, not under it.
    /// [CR 702.140c]
    MergeOver,
    /// Whether to change the result of a die roll, and how. [CR 706.2, 706.2b]
    AfterRoll,
    /// Which dice to roll again. [CR 706.2b, 706.8b]
    Reroll,
    /// Of coins of which some were won and some lost, or some heads and some tails, one counts:
    /// yes for one that was won, or came up heads. [CR 705.2]
    KeepCoin,
    /// What to put a sticker on. [CR 123.3]
    StickerOn,
    WhichSticker,
    /// After how many words of the name a name sticker goes. [CR 123.6b]
    WhereInName,
    /// Which of the cards of a permanent keeps the stickers. [CR 123.5c]
    KeepStickers,
    /// Which of several permissions a card is played with. [CR 601.3]
    Permission,
    /// Where something goes that would be put into two zones at once. [CR 400.6]
    WhereTo,
    /// The sector a creature is assigned to. [CR 702.158c]
    AssignSector,
    /// Which player chooses the modes. [CR 700.2e]
    WhoChooses,
    /// The opponent that an ability is about, as it is activated. [CR 602.2b]
    Opponent,
    /// Which opponent is the defending player. [CR 507.1]
    DefendingPlayer,
    /// Which of their commanders to put into the command zone from where they are now.
    /// [CR 903.9a]
    CommandZone,
    /// Whose life total one of the players gets. [CR 119.7, 119.8]
    LifeTotal,
    /// Which player of a team that shares its life total and its poison counters something
    /// happens to. [CR 701.34b, 810.9d, 810.9f]
    OneOfTeam,
    /// Which player of a team that takes its turns together does something first.
    /// [CR 103.6c, 121.2d]
    TeamOrder,
    /// What goes into the first of two piles. The rest is the second. [CR 700.3]
    Separate,
    /// One of two piles, which `Observation::piles` shows.
    ChoosePile,
    /// "You may". [CR 603.5, 608.2d]
    May,
    /// "You may pay". [CR 118.12]
    MayPay,
    /// "You may reveal this card as you draw it". [CR 121.9]
    RevealDrawn,
    Discard,
    Sacrifice,
    /// Which spell to cast without paying its mana cost, if any. [CR 608.2g]
    CastNow,
    /// As which of the things that are printed on it to cast a card. [CR 709.3, 712.8b]
    CastAs,
    /// Which permanents to leave tapped, of those that needn't untap, and which one to
    /// untap next if not all of them can. [CR 502.3]
    StayTapped,
    Untap,
    /// In which order objects enter the battlefield that do so at the same time, as far as
    /// that matters for their effects: the most recent one prevails. [CR 613.7m]
    TimestampOrder,
    /// Which cards to find. [CR 701.23a]
    Search,
    /// Choose without targeting. [CR 608.2d]
    ChooseObjects,
    /// Which half of a Room to unlock or lock. [CR 709.5f, 709.5g]
    WhichDoor,
    /// Whether to choose new targets for a copy. [CR 707.10c]
    NewTargets,
    /// Which target to change, if only one may be. [CR 115.7b]
    WhichTarget,
    /// Which replacement or prevention effect to apply next to an event. [CR 616.1]
    Replacement,
    /// How much of each part of simultaneous damage a shield is used for. [CR 615.7]
    WhichDamage,
    /// A source of damage. [CR 609.7a]
    DamageSource,
    /// Which card from outside the game to have as a companion, if any. [CR 103.2b]
    Companion,
    /// Which conspiracies from the sideboard to put into the command zone. [CR 103.2e]
    Conspiracies,
    /// Whether to reveal a card from the deck before the game, to set aside others for it.
    /// [CR 607.2n]
    RevealFromDeck,
    /// Which cards from outside the game to exile for it. [CR 607.2n]
    SetAside,
    /// Order cards put into a graveyard together, lowest first. [CR 404.3]
    GraveyardOrder,
    /// Order the cards that represented a permanent, in a library or exile, lowest or first one
    /// first. [CR 713.8a, 713.8b]
    PartsOrder,
}

/// What a card is turned into as it is cast. It is judged by that whether it can be.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Form {
    /// With its morph or disguise ability. [CR 702.37c, 702.168b]
    FaceDown,
    /// As an Aura. [CR 702.103a, 702.103b]
    Bestowed,
    /// As the nth of its other sets of characteristics (`Chars::other`): with its back face up, as
    /// an Adventure or Omen, prototyped, or one half of a split card, 1 for the left one.
    /// [CR 709.3, 712.8a, 712.8b, 716.3, 719.3, 721.3]
    Side(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Choice {
    Pass,
    PlayLand(ObjId),
    /// Play a double-faced card as a land with its back face up. [CR 712.9]
    PlayBack(ObjId),
    Cast(ObjId),
    /// Cast this card as something else than it is.
    CastAs {
        card: ObjId,
        form: Form,
    },
    /// Add the text of this card in the hand to the spell. [CR 601.2b, 702.47a]
    Splice(ObjId),
    /// Turn a face-down permanent face up as a special action, for this one of the costs
    /// that allow it: first those of its morph and disguise abilities, then its mana cost
    /// if it is manifested or cloaked. [CR 116.2b]
    TurnFaceUp {
        obj: ObjId,
        way: usize,
    },
    Activate {
        obj: ObjId,
        ability: u32,
    },
    /// Stop activating mana abilities and pay.
    Pay,
    /// Spend one mana like this. Mana made by different sources but alike otherwise
    /// is offered only once.
    Spend {
        kind: ManaType,
        source: ObjId,
        snow: bool,
        /// There are limits to what it can be spent on, or something happens when it
        /// is. [CR 106.6]
        special: bool,
    },
    /// Tap or exile this rather than pay the mana. [CR 701.67a, 702.51a, 702.66a, 702.126a]
    Instead(ObjId),
    Player(PlayerId),
    Mode(usize),
    /// Choose all modes, which costs more. [CR 702.42a]
    AllModes,
    /// Pay to ignore the effect of this static ability this turn. [CR 116.2d]
    Ignore {
        obj: ObjId,
        ability: usize,
    },
    /// Pay to end a continuous effect of yours: the nth of those in force. [CR 116.2c]
    EndEffect(usize),
    /// Unlock this half of a Room, 0 for the left one, or lock it if it is unlocked. When a player
    /// has priority, it is a special action. [CR 116.2m, 709.5e, 709.5f, 709.5g]
    Door {
        obj: ObjId,
        half: u8,
    },
    /// Roll the planar die, a special action that costs so much generic mana. [CR 116.2i, 901.9]
    RollPlanarDie {
        cost: u32,
    },
    /// Take the special action that this ability of a card allows. [CR 116.2e]
    Special {
        obj: ObjId,
        ability: usize,
    },
    /// Take the action that this ability of a card in the opening hand allows.
    /// [CR 103.6]
    OpeningHand {
        obj: ObjId,
        ability: usize,
    },
    /// No more modes, costs, or actions.
    Done,
    /// Pay the mana cost.
    NormalCost,
    /// The alternative or optional cost that is this ability of the card. Numbers after its last
    /// ability are what effects allow it to be cast for.
    AlternativeCost(usize),
    /// The alternative cost `cost`, for casting it as the ability `by` allows.
    CastWith {
        by: usize,
        cost: usize,
    },
    OptionalCost(usize),
    /// Ways to pay for one symbol; `PayLife` is 2 life.
    PayMana(ManaType),
    PayGeneric(u32),
    PayLife,
    /// Vote for this.
    Object(ObjId),
    /// Do what this ability allows after a roll: raise or lower the result of one of the dice, or
    /// for a `change` of 0 roll it again. [CR 706.2]
    AfterRoll {
        obj: ObjId,
        ability: usize,
        die: usize,
        result: i32,
        change: i32,
    },
    /// Roll this one of the dice again too, which had this result. [CR 706.2b, 706.8b]
    Reroll {
        die: usize,
        result: i32,
    },
    /// Put this one of the player's stickers on something, by position. [CR 123.3]
    Sticker(usize),
    /// The first or the second pile. [CR 700.3]
    Pile(usize),
    /// [CR 702.158b]
    Sector(Sector),
    /// Play it because this ability says that you may, or because of an ability of its own.
    /// [CR 601.3]
    Because {
        obj: ObjId,
        ability: usize,
    },
    /// [CR 400.6]
    ToZone(Zone),
    /// One of several things a cost allows, by position.
    PayWith(usize),
    /// A part of a cost: 0 is the mana, and n the nth other cost.
    PayPart(usize),
    /// Counters of the `kind`th kind (alphabetically, from 0) of those on it.
    Counter {
        on: ObjId,
        kind: usize,
    },
    /// Apply this cost reduction next: an ability of `source`.
    Reduce {
        source: ObjId,
        ability: usize,
    },
    /// Apply this replacement or prevention effect of `source` next: the nth of those that
    /// can be. [CR 616.1]
    Replace {
        source: ObjId,
        nth: usize,
        /// What the event is about, if there are several events to choose among.
        on: Option<ObjId>,
    },
    /// Undo a mana ability of this object, or keep what it did.
    Undo(ObjId),
    Keep(ObjId),
    /// One of the player's abilities that have triggered, by position.
    Trigger {
        source: ObjId,
        waiting: usize,
    },
    Mana(ManaType),
    Word(Word),
    /// Change this target: of which mode, which instance of the word "target", and
    /// which of its targets.
    /// This player gets the life total that `of` has.
    LifeTotal {
        player: PlayerId,
        of: PlayerId,
    },
    ChangeTarget {
        part: usize,
        target: usize,
        nth: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// Pick one. `reverses`, if set, is an option that is allowed but makes the
    /// action under way illegal, so that it is undone. [CR 734.1]
    Choose {
        options: Vec<Choice>,
        reverses: Option<usize>,
    },
    /// Pick one of these card names, with the position of it as the answer. Among picks, it is
    /// `Choice::Mode`. [CR 201.4]
    Name {
        names: Vec<Arc<str>>,
    },
    YesNo,
    /// A number from `min` to `max`.
    Number {
        min: u32,
        max: u32,
    },
    /// Pick between `min` and `max` of these. The order matters if `ordered`.
    Select {
        from: Vec<Entity>,
        min: usize,
        max: usize,
        ordered: bool,
    },
    /// Pick any number of these, as long as what they are worth adds up to `total` or more.
    /// `worth` has a number for each of them.
    Gather {
        from: Vec<Entity>,
        worth: Vec<u32>,
        total: u32,
    },
    /// Which creatures attack, and what: players, planeswalkers, or battles.
    Attack(Pairing),
    /// Which creatures block, and which attackers.
    Block(Pairing),
    /// Split `total` into one amount for each of these, none below `min_each`.
    Divide {
        total: u32,
        among: Vec<Entity>,
        min_each: u32,
        /// With trample, the rank of each of them; empty if it doesn't matter.
        ranks: Vec<Rank>,
        /// The most that each of them can get; empty if there is no such limit.
        most: Vec<u32>,
    },
}

/// Something can be assigned damage only if everything of lower rank is assigned lethal
/// damage. [CR 702.19b, 702.19c]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Rank {
    pub rank: u32,
    pub lethal: u32,
    /// It has to be given this much in any case, since the damage of another creature
    /// relies on it.
    pub least: u32,
}

/// Whether something of this rank can be given any, after `given` to the first ones.
fn may_give(ranks: &[Rank], rank: u32, given: &[u32]) -> bool {
    ranks.iter().zip(given).all(|(r, n)| r.rank >= rank || *n >= r.lethal)
}

/// A question for a player.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Decision {
    /// Whose choice it is under the rules.
    pub player: PlayerId,
    /// Who actually makes it. Differs when a player is controlled. [CR 724.5]
    pub decider: PlayerId,
    pub reason: Reason,
    pub kind: Kind,
    /// The object the question is about, if what is going on doesn't tell: which of
    /// several Auras is to enchant something.
    pub about: Option<ObjId>,
}

/// A complete answer. The variant must match the decision's kind.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Answer {
    Choose(usize),
    YesNo(bool),
    Number(u32),
    Select(Vec<Entity>),
    Attack(Vec<(ObjId, Entity)>),
    Block(Vec<(ObjId, ObjId)>),
    Divide(Vec<u32>),
}

/// One small choice on the way to a complete answer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pick {
    Choose(Choice),
    Yes,
    No,
    Number(u32),
    Take(Entity),
    Skip(Entity),
    Attack(ObjId, Entity),
    Block { blocker: ObjId, attacker: ObjId },
    Assign(Entity, u32),
}

/// What to do next when building an answer from picks.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Next {
    /// Choose one of these; there are always at least two.
    Pick(Vec<Pick>),
    Done(Answer),
}

impl Decision {
    /// All answers that can be built with `next`, unless there are more than
    /// `limit`.
    pub(crate) fn all_answers(&self, limit: usize) -> Option<Vec<Answer>> {
        let (mut out, mut todo) = (vec![], vec![vec![]]);
        while let Some(picks) = todo.pop() {
            if out.len() + todo.len() >= limit {
                return None;
            }
            match self.next(&picks) {
                Next::Done(a) => out.push(a),
                Next::Pick(options) => {
                    todo.extend((0..options.len()).map(|i| [&picks[..], &[i]].concat()));
                }
            }
        }
        Some(out)
    }

    /// Whether an answer is legal.
    pub fn check(&self, answer: &Answer) -> Result<(), String> {
        fn distinct<T: Ord + Clone>(ids: Vec<T>) -> Result<(), String> {
            let mut s = ids.clone();
            s.sort();
            s.dedup();
            if s.len() == ids.len() { Ok(()) } else { Err("the same object twice".to_string()) }
        }
        let ensure = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_string()) };
        match (&self.kind, answer) {
            (Kind::Choose { options, .. }, Answer::Choose(i)) => {
                ensure(*i < options.len(), "no such option")
            }
            (Kind::Name { names }, Answer::Choose(i)) => ensure(*i < names.len(), "no such name"),
            (Kind::YesNo, Answer::YesNo(_)) => Ok(()),
            (Kind::Number { min, max }, Answer::Number(n)) => {
                ensure((min..=max).contains(&n), "out of range")
            }
            (Kind::Select { from, min, max, .. }, Answer::Select(ids)) => {
                ensure((*min..=*max).contains(&ids.len()), "wrong number of objects")?;
                ensure(ids.iter().all(|i| from.contains(i)), "not one of the candidates")?;
                distinct(ids.clone())
            }
            (Kind::Gather { from, worth, total }, Answer::Select(ids)) => {
                let of = |i: &Entity| from.iter().position(|o| o == i).map(|n| u64::from(worth[n]));
                let all: Option<Vec<u64>> = ids.iter().map(of).collect();
                let all = all.ok_or("not one of the candidates")?;
                ensure(all.iter().sum::<u64>() >= u64::from(*total), "that isn't enough")?;
                distinct(ids.clone())
            }
            (Kind::Attack(p), Answer::Attack(v)) => p.check(v).map_err(str::to_string),
            (Kind::Block(p), Answer::Block(v)) => {
                let v: Vec<_> = v.iter().map(|(b, a)| (*b, Entity::Object(*a))).collect();
                p.check(&v).map_err(str::to_string)
            }
            (Kind::Divide { total, among, min_each, ranks, most }, Answer::Divide(v)) => {
                ensure(most.iter().zip(v).all(|(m, n)| n <= m), "an amount is too large")?;
                ensure(v.iter().all(|n| n >= min_each), "an amount is too small")?;
                ensure(v.len() == among.len(), "one amount per object is needed")?;
                let sum: u64 = v.iter().map(|x| u64::from(*x)).sum();
                ensure(sum == u64::from(*total), "amounts must add up to the total")?;
                let ok = |(r, n): (&Rank, &u32)| *n == 0 || may_give(ranks, r.rank, v);
                ensure(ranks.iter().zip(v).all(ok), "others need lethal damage first")?;
                let ok = |(r, n): (&Rank, &u32)| *n >= r.least;
                ensure(ranks.iter().zip(v).all(ok), "it needs more damage")
            }
            _ => Err("the answer is of the wrong kind".to_string()),
        }
    }

    /// Build an answer from small choices. `picks` are indices into the lists
    /// returned so far. Steps with one option are taken without being offered.
    /// Every legal answer can be reached (apart from orderings that make no
    /// difference), except that a choice that would only undo the current action
    /// is offered only when there is nothing else.
    ///
    /// # Panics
    /// If a pick is out of range or there are too many picks.
    pub fn next(&self, picks: &[usize]) -> Next {
        let mut picks = picks.iter().copied();
        let mut taken: Vec<Pick> = vec![];
        loop {
            let options = self.options(&taken);
            let i = match options.len() {
                0 => {
                    assert!(picks.next().is_none(), "too many picks");
                    return Next::Done(self.finish(&taken));
                }
                1 => 0,
                _ => match picks.next() {
                    Some(i) => i,
                    None => return Next::Pick(options),
                },
            };
            taken.push(options[i]);
        }
    }

    /// The options after `taken`; empty when the answer is complete.
    fn options(&self, taken: &[Pick]) -> Vec<Pick> {
        let n = taken.len();
        match &self.kind {
            Kind::Choose { .. } | Kind::Name { .. } | Kind::YesNo | Kind::Number { .. }
                if n > 0 =>
            {
                vec![]
            }
            Kind::Name { names } => {
                (0..names.len()).map(|i| Pick::Choose(Choice::Mode(i))).collect()
            }
            Kind::Choose { options, reverses } => {
                let hide = |i: usize| options.len() > 1 && *reverses == Some(i);
                let shown = options.iter().enumerate().filter(|(i, _)| !hide(*i));
                shown.map(|(_, c)| Pick::Choose(*c)).collect()
            }
            Kind::YesNo => vec![Pick::Yes, Pick::No],
            Kind::Number { min, max } => (*min..=*max).map(Pick::Number).collect(),
            Kind::Select { from, min, max, ordered } => {
                if *ordered || min == max {
                    // One at a time from those left.
                    if n == *max {
                        return vec![];
                    }
                    let left = from.iter().map(|o| Pick::Take(*o));
                    return left.filter(|p| !taken.contains(p)).collect();
                }
                // Decide about each candidate in turn.
                let have = taken.iter().filter(|p| matches!(p, Pick::Take(_))).count();
                let Some(&o) = from.get(n) else { return vec![] };
                let mut v = vec![];
                if have < *max {
                    v.push(Pick::Take(o));
                }
                if have + (from.len() - n - 1) >= *min {
                    v.push(Pick::Skip(o));
                }
                v
            }
            // Decide about each candidate in turn.
            Kind::Gather { from, worth, total } => {
                let Some(&o) = from.get(n) else { return vec![] };
                let taken = taken.iter().zip(worth).filter(|(p, _)| matches!(p, Pick::Take(_)));
                let others = taken.map(|(_, w)| w).chain(&worth[n + 1..]);
                let mut v = vec![Pick::Take(o)];
                if others.map(|w| u64::from(*w)).sum::<u64>() >= u64::from(*total) {
                    v.push(Pick::Skip(o));
                }
                v
            }
            Kind::Attack(p) | Kind::Block(p) => {
                let pair = |p: &Pick| match p {
                    Pick::Attack(a, d) => Some((*a, *d)),
                    Pick::Block { blocker, attacker } => Some((*blocker, (*attacker).into())),
                    _ => None,
                };
                let steps = p.steps(&taken.iter().map(pair).collect::<Vec<_>>());
                let pick = |(creature, pair): (ObjId, Option<Pair>)| match pair {
                    None => Pick::Skip(creature.into()),
                    Some((blocker, Entity::Object(attacker)))
                        if matches!(self.kind, Kind::Block(_)) =>
                    {
                        Pick::Block { blocker, attacker }
                    }
                    Some((a, d)) => Pick::Attack(a, d),
                };
                steps.into_iter().map(pick).collect()
            }
            Kind::Divide { total, among, min_each, ranks, most } => {
                let amount = |p: &Pick| if let Pick::Assign(_, x) = p { *x } else { 0 };
                let mut given: Vec<u32> = taken.iter().map(amount).collect();
                if n == among.len() {
                    return vec![];
                }
                let left = total - given.iter().sum::<u32>();
                let least = |i: usize| ranks.get(i).map_or(*min_each, |r| r.least.max(*min_each));
                let later: u32 = (n + 1..among.len()).map(least).sum();
                // Whether what is left then can go to someone.
                let mut works = |x: u32| {
                    given.truncate(n);
                    given.push(x);
                    let can = |r: &Rank| may_give(ranks, r.rank, &given);
                    ranks.is_empty()
                        || (x == 0 || can(&ranks[n]))
                            && (x == left || ranks[n + 1..].iter().any(can))
                };
                let from = if n + 1 == among.len() { left } else { least(n) };
                // The others can't always take the rest.
                let theirs = most.get(n + 1..).filter(|_| !most.is_empty());
                let theirs = theirs.map_or(u32::MAX, |v| v.iter().sum());
                let from = from.max(left.saturating_sub(theirs));
                let limit = most.get(n).copied().unwrap_or(u32::MAX);
                let all = from..=left.saturating_sub(later).min(limit);
                all.filter(|x| works(*x)).map(|x| Pick::Assign(among[n], x)).collect()
            }
        }
    }

    fn finish(&self, taken: &[Pick]) -> Answer {
        let each = taken.iter();
        match &self.kind {
            Kind::Choose { options, .. } => {
                let i = options.iter().position(|o| Pick::Choose(*o) == taken[0]);
                Answer::Choose(i.unwrap())
            }
            Kind::Name { .. } => match taken[0] {
                Pick::Choose(Choice::Mode(i)) => Answer::Choose(i),
                _ => unreachable!("only names are offered"),
            },
            Kind::YesNo => Answer::YesNo(taken[0] == Pick::Yes),
            Kind::Number { .. } => match taken[0] {
                Pick::Number(n) => Answer::Number(n),
                _ => unreachable!("only numbers are offered"),
            },
            Kind::Select { .. } | Kind::Gather { .. } => Answer::Select(
                each.filter_map(|p| if let Pick::Take(o) = p { Some(*o) } else { None }).collect(),
            ),
            Kind::Attack(_) => Answer::Attack(
                each.filter_map(|p| if let Pick::Attack(a, d) = p { Some((*a, *d)) } else { None })
                    .collect(),
            ),
            Kind::Block(_) => Answer::Block(
                each.filter_map(|p| match p {
                    Pick::Block { blocker, attacker } => Some((*blocker, *attacker)),
                    _ => None,
                })
                .collect(),
            ),
            Kind::Divide { .. } => Answer::Divide(
                each.filter_map(|p| if let Pick::Assign(_, x) = p { Some(*x) } else { None })
                    .collect(),
            ),
        }
    }
}

impl Game {
    /// The one place where players are asked anything. The asking frame must be
    /// on top of the stack; it reads the answer with `take_*` when next stepped.
    /// If there is no answer then, it must ask again (see `Game::sample`).
    pub(crate) fn ask(&mut self, player: PlayerId, reason: Reason, kind: Kind) {
        self.ask_about(player, reason, kind, None);
    }
    pub(crate) fn ask_about(
        &mut self,
        player: PlayerId,
        reason: Reason,
        kind: Kind,
        about: Option<ObjId>,
    ) {
        debug_assert!(self.answer.is_none() && self.pending.is_none());
        let Some(player) = self.answers_for(player, reason) else { return };
        self.decisions += 1;
        if self.decisions > self.config.decision_limit {
            self.result = Some(GameResult::Aborted(AbortReason::DecisionLimit));
            return;
        }
        self.share_knowledge();
        let d = Decision { player, decider: self.decider(player), reason, kind, about };
        if self.config.auto_forced
            && let Next::Done(answer) = d.next(&[])
        {
            self.accept(&d, answer, true);
        } else {
            self.pending = Some(d);
        }
    }

    pub(crate) fn ask_order(&mut self, player: PlayerId, reason: Reason, from: &[ObjId]) {
        let n = from.len();
        let from = from.iter().map(|o| Entity::Object(*o)).collect();
        self.ask(player, reason, Kind::Select { from, min: n, max: n, ordered: true });
    }

    pub(crate) fn accept(&mut self, d: &Decision, answer: Answer, auto: bool) {
        if self.config.record_log {
            self.log.push(LogEntry::Decision {
                player: d.player,
                decider: d.decider,
                reason: d.reason,
                answer: answer.clone(),
                auto,
            });
        }
        self.note_choice(d, &answer);
        if let (Reason::Priority, Kind::Choose { options, .. }, Answer::Choose(i)) =
            (d.reason, &d.kind, &answer)
        {
            self.chosen = Some(options[*i]);
        }
        self.answer = Some(self.drawn_from_piles(d, answer));
    }

    /// Of face-down cards in exile that a player can't look at, they choose only a pile: those
    /// exiled at the same time. Which card of it that is, is random. [CR 406.4]
    fn drawn_from_piles(&mut self, d: &Decision, answer: Answer) -> Answer {
        let (Kind::Select { from, ordered: false, .. }, Answer::Select(chosen)) =
            (&d.kind, &answer)
        else {
            return answer;
        };
        let pile = |g: &Game, e: &Entity| {
            let o = g.object(e.object()?)?;
            let unseen = o.zone == crate::state::Zone::Exile
                && o.is_face_down()
                && !o.known_by.contains(d.player);
            unseen.then_some((o.arrived, o.owner))
        };
        let mut out = chosen.clone();
        for i in 0..out.len() {
            let Some(which) = pile(self, &chosen[i]) else { continue };
            let left = |e: &&Entity| pile(self, e) == Some(which) && !out[..i].contains(e);
            let left: Vec<_> = from.iter().filter(left).copied().collect();
            let one = self.rng.below(left.len());
            out[i] = left[one];
        }
        Answer::Select(out)
    }

    pub(crate) fn take_choice(&mut self) -> Option<usize> {
        self.answer.take().map(|a| match a {
            Answer::Choose(i) => i,
            _ => unreachable!("checked on submission"),
        })
    }
    pub(crate) fn take_yes(&mut self) -> Option<bool> {
        self.answer.take().map(|a| match a {
            Answer::YesNo(b) => b,
            _ => unreachable!("checked on submission"),
        })
    }
    pub(crate) fn take_number(&mut self) -> Option<u32> {
        self.answer.take().map(|a| match a {
            Answer::Number(n) => n,
            _ => unreachable!("checked on submission"),
        })
    }
    pub(crate) fn take_entities(&mut self) -> Option<Vec<Entity>> {
        self.answer.take().map(|a| match a {
            Answer::Select(v) => v,
            _ => unreachable!("checked on submission"),
        })
    }
    pub(crate) fn take_objects(&mut self) -> Option<Vec<ObjId>> {
        self.take_entities().map(|v| v.into_iter().filter_map(Entity::object).collect())
    }
    pub(crate) fn take_division(&mut self) -> Option<Vec<u32>> {
        self.answer.take().map(|a| match a {
            Answer::Divide(v) => v,
            _ => unreachable!("checked on submission"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn decision(kind: Kind) -> Decision {
        let p = PlayerId(0);
        Decision { player: p, decider: p, reason: Reason::Priority, kind, about: None }
    }
    /// All answers that can be built from picks. Each path must end in a different one.
    fn reachable(d: &Decision) -> HashSet<Answer> {
        let (mut out, mut todo) = (HashSet::new(), vec![vec![]]);
        while let Some(picks) = todo.pop() {
            match d.next(&picks) {
                Next::Done(a) => {
                    assert_eq!(d.check(&a), Ok(()));
                    assert!(out.insert(a.clone()), "{a:?} reached twice");
                }
                Next::Pick(options) => {
                    assert!(options.len() >= 2);
                    todo.extend((0..options.len()).map(|i| [&picks[..], &[i]].concat()));
                }
            }
        }
        out
    }
    fn ids(n: u32) -> Vec<Entity> {
        (1..=n).map(|i| ObjId(i).into()).collect()
    }

    #[test]
    fn picks_reach_every_selection() {
        for n in 0..=4 {
            for max in 0..=n {
                for min in 0..=max {
                    let kind = |ordered| Kind::Select {
                        from: ids(n),
                        min: min as usize,
                        max: max as usize,
                        ordered,
                    };
                    // As sets: every subset of an allowed size.
                    let sizes = |s: &u32| (min..=max).contains(&s.count_ones());
                    let subsets = (0..1u32 << n).filter(sizes).count();
                    let found = reachable_sets(&decision(kind(false)));
                    assert_eq!(found, subsets, "{min}..={max} of {n}");
                    if min == max {
                        let orders: u32 = (0..max).map(|i| n - i).product();
                        assert_eq!(reachable(&decision(kind(true))).len(), orders as usize);
                    }
                }
            }
        }
    }
    #[test]
    fn picks_reach_every_gathering() {
        let worth = vec![3, 0, 1, 2];
        for total in 0..=6 {
            let kind = Kind::Gather { from: ids(4), worth: worth.clone(), total };
            let sum = |s: u32| (0..4).filter(|i| s >> i & 1 == 1).map(|i| worth[i]).sum::<u32>();
            let enough = (0..16).filter(|s| sum(*s) >= total).count();
            assert_eq!(reachable_sets(&decision(kind)), enough, "{total}");
        }
    }
    /// Number of distinct sets among reachable selections.
    fn reachable_sets(d: &Decision) -> usize {
        let sorted = |a| {
            let Answer::Select(mut v) = a else { panic!() };
            v.sort();
            v
        };
        reachable(d).into_iter().map(sorted).collect::<HashSet<_>>().len()
    }

    #[test]
    fn picks_reach_every_attack_and_block() {
        let [a, b, x, y] = [1, 2, 3, 4].map(ObjId);
        let [p, q] = [1, 2].map(|i| Entity::Player(PlayerId(i)));
        let grid = |v: &[(ObjId, Entity)]| Pairing { pairs: v.to_vec(), ..Pairing::default() };
        let d = decision(Kind::Attack(grid(&[(a, p), (a, q), (b, p), (b, q)])));
        assert_eq!(reachable(&d).len(), 9);
        assert!(reachable(&d).contains(&Answer::Attack(vec![(b, q)])));
        let d = decision(Kind::Block(grid(&[(a, x.into()), (a, y.into()), (b, y.into())])));
        let found = reachable(&d);
        assert_eq!(found.len(), 6);
        assert!(found.contains(&Answer::Block(vec![(a, x), (b, y)])));
        assert!(found.contains(&Answer::Block(vec![])));
    }

    #[test]
    fn picks_reach_every_division() {
        // Ways to split 4 among 3: C(6, 2).
        let d = decision(Kind::Divide {
            total: 4,
            among: ids(3),
            min_each: 1,
            ranks: vec![],
            most: vec![],
        });
        assert_eq!(reachable(&d).len(), 3);
        assert!(d.check(&Answer::Divide(vec![4, 0, 0])).is_err());
        let d = decision(Kind::Divide {
            total: 4,
            among: ids(3),
            min_each: 0,
            ranks: vec![],
            most: vec![],
        });
        assert_eq!(reachable(&d).len(), 15);
        assert!(reachable(&d).contains(&Answer::Divide(vec![1, 0, 3])));
    }

    #[test]
    fn picks_reach_every_division_with_limits() {
        let kind = Kind::Divide {
            total: 3,
            among: ids(3),
            min_each: 0,
            ranks: vec![],
            most: vec![2, 1, 2],
        };
        let ways = [[2, 1, 0], [2, 0, 1], [1, 1, 1], [1, 0, 2], [0, 1, 2]];
        let ways: HashSet<_> = ways.map(|v| Answer::Divide(v.to_vec())).into();
        assert_eq!(reachable(&decision(kind)), ways);
    }

    // Two blockers that need 2 and 1 (the second in any case), then a planeswalker that needs 2, then its
    // controller. [CR 702.19b, 702.19c]
    #[test]
    fn picks_reach_every_division_with_ranks() {
        let ranks = [(0, 2, 0), (0, 1, 1), (1, 2, 0), (2, 0, 0)];
        let ranks: Vec<_> =
            ranks.iter().map(|&(rank, lethal, least)| Rank { rank, lethal, least }).collect();
        for total in 1..8 {
            let kind = Kind::Divide {
                total,
                among: ids(4),
                min_each: 0,
                ranks: ranks.clone(),
                most: vec![],
            };
            let found = reachable(&decision(kind));
            let to = |n: u32| (0..=total).filter(move |x| x + n <= total);
            let mut legal = HashSet::new();
            for a in to(0) {
                for b in to(a) {
                    for c in to(a + b) {
                        let d = total - a - b - c;
                        let blockers = a >= 2 && b >= 1;
                        if b >= 1 && (c + d == 0 || blockers) && (d == 0 || c >= 2) {
                            legal.insert(Answer::Divide(vec![a, b, c, d]));
                        }
                    }
                }
            }
            assert_eq!(found, legal, "{total}");
        }
    }

    #[test]
    fn a_reversing_option_is_hidden_unless_it_is_the_only_one() {
        let choose = |options: Vec<Choice>| {
            let reverses = Some(options.len() - 1);
            decision(Kind::Choose { options, reverses })
        };
        let (act, pay) = (Choice::PlayLand(ObjId(1)), Choice::Pay);
        let answers = |v: &[usize]| v.iter().map(|i| Answer::Choose(*i)).collect::<HashSet<_>>();
        assert_eq!(reachable(&choose(vec![act, Choice::Pass, pay])), answers(&[0, 1]));
        assert_eq!(reachable(&choose(vec![pay])), answers(&[0]));
        let d = decision(Kind::YesNo);
        assert_eq!(reachable(&d), [true, false].map(Answer::YesNo).into());
        let d = decision(Kind::Number { min: 2, max: 4 });
        assert_eq!(reachable(&d), [2, 3, 4].map(Answer::Number).into());
        assert!(d.check(&Answer::Number(1)).is_err() && d.check(&Answer::Number(5)).is_err());
    }
}
