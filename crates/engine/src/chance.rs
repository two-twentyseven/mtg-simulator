//! Flipping coins and rolling dice. CR 705, 706.

use crate::{
    card::{Ability, Cost, Effect},
    decision::{Choice, Kind, Reason},
    eval::Scope,
    event::Event,
    kinds::Has,
    state::Game,
    types::{Entity, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How far it is.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) enum Chance {
    /// The coins or dice in the batch just committed are flipped or rolled now.
    Throw,
    /// These players flipped several coins for one, with different results, and choose which one
    /// counts. The results that are settled.
    Keep(Vec<PlayerId>, Vec<(PlayerId, bool)>),
    /// Dice are on the table, and their results can still be changed.
    Dice(Box<Dice>),
    /// The results are in the batch just committed.
    Count,
    /// They have been stored.
    Stored,
    /// Stored results are being picked, by position, to be rolled again.
    PickStored(Vec<usize>),
}
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Dice {
    dice: Vec<Die>,
    /// The abilities that have been used, for which die.
    used: Vec<(ObjId, usize, usize)>,
    /// Who may still change results, and whether rerolls are done for the first of them.
    left: Vec<PlayerId>,
    rerolled: bool,
    /// What is being paid for.
    change: Option<Change>,
    /// The game before paying.
    pub before: Option<Arc<Game>>,
}
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
struct Change {
    /// More than one only for a reroll, for which `by` is 0.
    dice: Vec<usize>,
    by: i32,
    paid: bool,
    once: Option<Event>,
}
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
struct Die {
    player: PlayerId,
    sides: u32,
    natural: u32,
    result: i32,
    plus: i32,
}
pub(crate) enum Next {
    Done,
    Propose(Vec<Event>, Chance),
    Ask(PlayerId, Reason, Kind, Chance),
    Pay { player: PlayerId, cost: Vec<Cost>, scope: Box<Scope>, unpaid: Chance, paid: Box<Dice> },
    GoBack(Arc<Game>),
}

impl Game {
    /// The next part of an instruction to flip coins or roll dice. Without an answer to a
    /// question, it is asked again; see `Game::sample`.
    pub(crate) fn step_chance(
        &mut self,
        effect: &Effect,
        doing: Option<Chance>,
        s: &mut Scope,
    ) -> Next {
        match (effect, doing) {
            (
                Effect::FlipCoin { who, count, slot, .. }
                | Effect::RollDice { who, count, slot, .. },
                None,
            ) => {
                s.numbers.insert(slot.clone(), 0);
                s.slots.insert(slot.clone(), vec![]);
                let who = self.ref_players(who, s);
                let mut events = vec![];
                for player in self.apnap().filter(|p| who.contains(p)) {
                    let count = self.value(count, s, Some(Entity::Player(player))).max(0) as u32;
                    if let Effect::RollDice { sides, .. } = effect {
                        let (sides, ignored) = (*sides, 0);
                        events.push(Event::RollDice { player, sides, count, ignored });
                    } else {
                        let coin = Event::FlipCoin { player, coins: 1, heads: false };
                        events.extend(std::iter::repeat_n(coin, count as usize));
                    }
                }
                events.retain(|e| !matches!(e, Event::RollDice { count: 0, .. }));
                propose(events, Chance::Throw)
            }
            // [CR 901.9, 901.9a, 901.9b]
            (Effect::RollPlanarDie { who, special }, None) => {
                let who = self.ref_players(who, s);
                let who: Vec<_> = self.apnap().filter(|p| who.contains(p)).collect();
                let rolls = who.into_iter().map(|p| self.planar_roll(p, *special)).collect();
                propose(rolls, Chance::Count)
            }
            (Effect::RollPlanarDie { .. }, Some(Chance::Count)) => {
                propose(self.after_planar_roll(), Chance::Stored)
            }
            // [CR 705.2, 705.3]
            (Effect::FlipCoin { .. }, Some(Chance::Throw)) => {
                let (mut mixed, mut kept) = (vec![], vec![]);
                for e in &self.committed {
                    let Event::FlipCoin { player, coins, heads } = e else { continue };
                    let all = (0..*coins).map(|_| *heads || self.rng.below(2) == 0);
                    let won = all.filter(|won| *won).count() as u32;
                    if won == 0 || won == *coins {
                        kept.push((*player, won > 0));
                    } else {
                        mixed.push(*player);
                    }
                }
                self.keep_coins(effect, mixed, kept)
            }
            (_, Some(Chance::Keep(mut mixed, mut kept))) => {
                if let Some(yes) = self.take_yes() {
                    kept.push((mixed.remove(0), yes));
                }
                self.keep_coins(effect, mixed, kept)
            }
            (Effect::FlipCoin { slot, until_lost, .. }, Some(Chance::Count)) => {
                let mut again = vec![];
                let mut lost = false;
                for e in &self.committed {
                    let Event::Coin { player, won, .. } = e else { continue };
                    lost |= !won;
                    if *won {
                        *s.numbers.entry(slot.clone()).or_default() += 1;
                        let winners = s.slots.entry(slot.clone()).or_default();
                        if !winners.contains(&Entity::Player(*player)) {
                            winners.push(Entity::Player(*player));
                        }
                        again.push(Event::FlipCoin { player: *player, coins: 1, heads: false });
                    }
                }
                let again = if *until_lost && !lost { again } else { vec![] };
                propose(again, Chance::Throw)
            }
            // [CR 706.8b]
            (Effect::RerollStored, None) => self.pick_stored(vec![], s),
            (Effect::RerollStored, Some(Chance::PickStored(mut picked))) => {
                let Some(i) = self.take_choice() else { return self.pick_stored(picked, s) };
                let stored = self.stored_dice(s);
                match (0..stored.len()).filter(|i| !picked.contains(i)).nth(i) {
                    Some(i) => {
                        picked.push(i);
                        self.pick_stored(picked, s)
                    }
                    None => self.reroll_stored(&picked, s),
                }
            }
            // Which of several equal rolls is ignored makes no difference. [CR 706.2, 706.6]
            (_, Some(Chance::Throw)) => {
                let plus = match effect {
                    Effect::RollDice { plus: Some(v), .. } => self.value(v, s, None),
                    _ => 0,
                };
                let mut dice = vec![];
                for e in &self.committed {
                    let Event::RollDice { player, sides, count, ignored } = *e else { continue };
                    let mut rolls: Vec<_> =
                        (0..count).map(|_| self.rng.below(sides as usize) as u32 + 1).collect();
                    for _ in 0..ignored {
                        let lowest = rolls.iter().enumerate().min_by_key(|(_, n)| **n);
                        let Some((i, _)) = lowest else { break };
                        rolls.remove(i);
                    }
                    dice.extend(rolls.into_iter().map(|natural| Die {
                        player,
                        sides,
                        natural,
                        result: natural as i32 + plus,
                        plus,
                    }));
                }
                let mut left: Vec<_> = dice.iter().map(|d| d.player).collect();
                left.dedup();
                let (used, rerolled, change, before) = (vec![], false, None, None);
                self.after_roll(Box::new(Dice { dice, used, left, rerolled, change, before }))
            }
            (_, Some(Chance::Dice(dice))) => self.change_roll(dice),
            (_, Some(Chance::Count)) => {
                let dice: Vec<_> = self
                    .committed
                    .iter()
                    .filter_map(|e| match e {
                        Event::Die { sides, result, .. } => Some((*sides, *result)),
                        _ => None,
                    })
                    .collect();
                let store = match effect {
                    Effect::RollDice { slot, store, .. } => {
                        for (i, (_, n)) in dice.iter().enumerate() {
                            *s.numbers.entry(slot.clone()).or_default() += n;
                            s.numbers.insert(format!("{slot} {}", i + 1).into(), *n);
                        }
                        *store
                    }
                    _ => true,
                };
                if !store || dice.is_empty() || self.objects.get(s.source).is_none() {
                    return Next::Done;
                }
                let dice = [self.stored_dice(s), dice].concat();
                propose(
                    vec![Event::StoreDice { obj: s.source, given: s.given, dice }],
                    Chance::Stored,
                )
            }
            (_, Some(Chance::Stored)) => Next::Done,
            _ => unreachable!("only for coins and dice"),
        }
    }
    fn keep_coins(
        &mut self,
        effect: &Effect,
        mixed: Vec<PlayerId>,
        kept: Vec<(PlayerId, bool)>,
    ) -> Next {
        if let Some(p) = mixed.first() {
            return Next::Ask(*p, Reason::KeepCoin, Kind::YesNo, Chance::Keep(mixed, kept));
        }
        let called = !matches!(effect, Effect::FlipCoin { uncalled: true, .. });
        let coin = |(player, won)| Event::Coin { player, won, called };
        propose(kept.into_iter().map(coin).collect(), Chance::Count)
    }

    // ---- Changing results ----

    /// What the player may do to their dice: rerolls first, then changes by 1. [CR 706.2b]
    fn roll_changes(
        &self,
        f: &Dice,
        p: PlayerId,
    ) -> Vec<(Choice, Vec<Cost>, Scope, Option<Event>)> {
        let mut out = vec![];
        for w in self.working(&[Has::AfterRoll]).filter(|w| w.you == p && w.lasting.is_none()) {
            let Ability::AfterRoll { cost, reroll, once } = w.ability else { continue };
            let (obj, ability) = (w.source, w.index);
            if *reroll == f.rerolled || *once && self.times_used(obj, w.this) > 0 {
                continue;
            }
            let scope = w.scope();
            let Some(cost) = self.concrete(cost, &scope) else { continue };
            if !self.could_pay(p, &cost, &scope) {
                continue;
            }
            let event = Event::Used { obj, ability: w.this, once: false, done: None };
            let changes: &[i32] = if *reroll { &[0] } else { &[1, -1] };
            for (die, d) in f.dice.iter().enumerate().filter(|(_, d)| d.player == p) {
                if f.used.contains(&(obj, ability, die)) {
                    continue;
                }
                out.extend(changes.iter().map(|change| {
                    let (result, change) = (d.result, *change);
                    let choice = Choice::AfterRoll { obj, ability, die, result, change };
                    (choice, cost.clone(), scope.clone(), once.then(|| event.clone()))
                }));
            }
        }
        out
    }
    /// Let players change the results, or announce them.
    fn after_roll(&mut self, mut f: Box<Dice>) -> Next {
        while let Some(p) = f.left.first().copied() {
            let mut options: Vec<_> = self.roll_changes(&f, p).into_iter().map(|c| c.0).collect();
            if !options.is_empty() {
                options.push(Choice::Done);
                let kind = Kind::Choose { options, reverses: None };
                return Next::Ask(p, Reason::AfterRoll, kind, Chance::Dice(f));
            }
            f.next_kind();
        }
        let die = |d: &Die| {
            let Die { player, sides, natural, result, .. } = *d;
            Event::Die { player, sides, natural, result }
        };
        propose(f.dice.iter().map(die).collect(), Chance::Count)
    }
    /// A player has chosen, or paid, or neither.
    fn change_roll(&mut self, mut f: Box<Dice>) -> Next {
        let p = f.left[0];
        let Some(mut change) = f.change.take() else {
            // They tried to pay and didn't, or are asked afresh in a sampled game.
            let Some(i) = self.take_choice() else { return self.after_roll(f) };
            let Some((choice, cost, scope, once)) = self.roll_changes(&f, p).into_iter().nth(i)
            else {
                f.next_kind();
                return self.after_roll(f);
            };
            let Choice::AfterRoll { obj, ability, die, change, .. } = choice else {
                unreachable!("nothing else is offered")
            };
            f.used.push((obj, ability, die));
            let unpaid = Chance::Dice(f.clone());
            f.change = Some(Change { dice: vec![die], by: change, paid: false, once });
            let scope = Box::new(scope);
            return Next::Pay { player: p, cost, scope, unpaid, paid: f };
        };
        if !change.paid {
            let before = f.before.take();
            if self.paid.take().is_none() {
                return Next::GoBack(before.expect("kept when paying began"));
            }
            change.paid = true;
            if let Some(e) = change.once.take() {
                f.change = Some(change);
                return Next::Propose(vec![e], Chance::Dice(f));
            }
        }
        if change.by != 0 {
            f.dice[change.dice[0]].result += change.by;
            return self.after_roll(f);
        }
        // "One or more dice you rolled."
        let others = |change: &Change| -> Vec<usize> {
            let theirs = f.dice.iter().enumerate().filter(|(_, d)| d.player == p);
            theirs.map(|(i, _)| i).filter(|i| !change.dice.contains(i)).collect()
        };
        let mut done = false;
        if let Some(i) = self.take_choice() {
            match others(&change).get(i) {
                Some(i) => change.dice.push(*i),
                None => done = true,
            }
        }
        let more = others(&change);
        if !done && !more.is_empty() {
            let results = more.into_iter().map(|die| (die, f.dice[die].result)).collect();
            f.change = Some(change);
            return Next::Ask(p, Reason::Reroll, which(results), Chance::Dice(f));
        }
        for i in change.dice {
            let d = &mut f.dice[i];
            d.natural = self.rng.below(d.sides as usize) as u32 + 1;
            d.result = d.natural as i32 + d.plus;
        }
        self.after_roll(f)
    }

    // ---- Stored results ----

    /// [CR 706.8a, 706.8c]
    fn stored_dice(&self, s: &Scope) -> Vec<(u32, i32)> {
        let links = self.objects.get(s.source).and_then(|o| o.linked.get(&s.given));
        links.map(|l| l.dice.clone()).unwrap_or_default()
    }
    fn pick_stored(&mut self, picked: Vec<usize>, s: &Scope) -> Next {
        let stored = self.stored_dice(s).into_iter().enumerate();
        let left: Vec<_> =
            stored.filter(|(i, _)| !picked.contains(i)).map(|(i, (_, n))| (i, n)).collect();
        if left.is_empty() {
            return self.reroll_stored(&picked, s);
        }
        Next::Ask(s.you, Reason::Reroll, which(left), Chance::PickStored(picked))
    }
    /// They stop being stored, and as many dice of each kind are rolled. [CR 706.8b]
    fn reroll_stored(&mut self, picked: &[usize], s: &Scope) -> Next {
        let stored = self.stored_dice(s);
        let kept = (0..stored.len()).filter(|i| !picked.contains(i)).map(|i| stored[i]).collect();
        let mut kinds: Vec<_> = picked.iter().map(|i| stored[*i].0).collect();
        kinds.sort_unstable();
        let mut events: Vec<_> = kinds
            .chunk_by(|a, b| a == b)
            .map(|k| Event::RollDice {
                player: s.you,
                sides: k[0],
                count: k.len() as u32,
                ignored: 0,
            })
            .collect();
        if !events.is_empty() {
            events.push(Event::StoreDice { obj: s.source, given: s.given, dice: kept });
        }
        propose(events, Chance::Throw)
    }
}
impl Dice {
    /// After rerolls come the other changes, and then the next player.
    fn next_kind(&mut self) {
        if self.rerolled {
            self.left.remove(0);
        }
        self.rerolled = !self.rerolled;
    }
}
fn which(dice: Vec<(usize, i32)>) -> Kind {
    let options = dice.into_iter().map(|(die, result)| Choice::Reroll { die, result });
    Kind::Choose { options: options.chain([Choice::Done]).collect(), reverses: None }
}
fn propose(events: Vec<Event>, then: Chance) -> Next {
    if events.is_empty() { Next::Done } else { Next::Propose(events, then) }
}
