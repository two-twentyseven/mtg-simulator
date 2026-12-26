//! What casting a spell or activating an ability costs in total (CR 118.7, 601.2f).

use crate::{
    announce::{Need, reduce, split_cost},
    card::{Ability, Adjust, Affected, Condition, Cost, CostChange, Value},
    eval::{Paying, Scope},
    kinds::Has,
    state::Game,
    types::{Entity, ManaCost, ManaSymbol, ManaType, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An ability or effect that changes costs: its scope and which one it is.
pub(crate) type Changer = (Scope, usize, Arc<CostChange>);

/// What changes the costs of other things, collected once for many costs.
#[derive(Clone, Default)]
pub(crate) struct Changers {
    pub(crate) costs: Vec<Changer>,
    /// Some ability lets mana be spent as though it were something else.
    pub(crate) any_mana: bool,
}

/// One cost reduction about to be applied. [CR 601.2f]
#[derive(Clone, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub struct Reduction {
    pub(crate) source: ObjId,
    pub(crate) ability: usize,
    mana: ManaCost,
    colored_only: bool,
    leaves_one: bool,
}

impl Reduction {
    /// The first symbol of which the player still chooses a half, and the halves that would take
    /// something off, or the first one if neither would. [CR 118.7e]
    pub(crate) fn halves(&self, mana: &[Need]) -> Option<(usize, Vec<ManaSymbol>)> {
        let mut all = self.mana.0.iter().enumerate().map(|(i, m)| (i, m.as_reduction()));
        let (i, mut halves) = all.find(|(_, halves)| halves.len() > 1)?;
        let first = halves[0];
        halves.retain(|half| {
            let mut left = mana.to_vec();
            reduce(&mut left, &ManaCost(vec![*half]), self.colored_only, 0);
            left.len() < mana.len()
        });
        Some((i, if halves.is_empty() { vec![first] } else { halves }))
    }
    pub(crate) fn settle(&mut self, i: usize, half: ManaSymbol) {
        self.mana.0[i] = half;
    }
    pub(crate) fn apply(&self, mana: &mut Vec<Need>) {
        let least = if self.leaves_one { mana.len().min(1) } else { 0 };
        reduce(mana, &self.mana, self.colored_only, least);
    }
}

/// Apply reductions in the order that saves the most: first those that can't reduce
/// everything.
pub(crate) fn cheapest(mana: &mut Vec<Need>, mut left: Vec<Reduction>) {
    left.sort_by_key(|r| !(r.colored_only || r.leaves_one));
    left.iter().for_each(|r| r.apply(mana));
}

/// Whether it matters which of these is applied first. [CR 601.2f]
pub(crate) fn order_matters(mana: &[Need], left: &[Reduction]) -> bool {
    let (mut best, mut worst) = (mana.to_vec(), mana.to_vec());
    cheapest(&mut best, left.to_vec());
    let mut last = left.to_vec();
    last.sort_by_key(|r| r.colored_only || r.leaves_one);
    last.iter().for_each(|r| r.apply(&mut worst));
    best != worst
}

/// The least that can be left, whichever halves of hybrid symbols are chosen. If that can be
/// different mana, as much of any type. [CR 118.7e]
fn least_left(mana: &[Need], left: Vec<Reduction>) -> Vec<Need> {
    let open = left.iter().enumerate().find_map(|(n, r)| Some((n, r.halves(mana)?)));
    let Some((n, (i, halves))) = open else {
        let mut mana = mana.to_vec();
        cheapest(&mut mana, left);
        return mana;
    };
    let each = halves.into_iter().map(|half| {
        let mut left = left.clone();
        left[n].settle(i, half);
        least_left(mana, left)
    });
    let mut each: Vec<_> = each.collect();
    let least = each.iter().map(Vec::len).min().unwrap_or(0);
    each.retain(|m| m.len() == least);
    each.dedup();
    if each.len() == 1 { each.remove(0) } else { vec![Need::Any; least] }
}

impl Game {
    /// The abilities that change costs of other things.
    pub(crate) fn cost_changers(&self) -> Changers {
        let mut out = Changers::default();
        for w in self.working(&[Has::AnyMana, Has::CostChange]) {
            out.any_mana |= matches!(w.ability, Ability::AnyMana { .. });
            let c = changer(w.ability, w.index, || w.scope());
            out.costs.extend(c.filter(|(_, _, c)| c.of != Affected::This));
        }
        out
    }

    /// Those that apply to what is being paid for, how many times, and the scope for
    /// their values. While the targets aren't chosen yet (`guess`), any reduction that
    /// depends on them might apply.
    fn changes_for(&self, all: &[Changer], s: &Scope, guess: bool) -> Vec<(Changer, usize)> {
        // With what is taken to be paid with.
        let c = self.chars(s.source);
        let own_scope = |o, i| {
            let (slots, assumed) = (s.slots.clone(), s.assumed.clone());
            Scope {
                you: s.you,
                slots,
                assumed,
                modes: s.modes,
                ..self.own_scope(o).given(c.ability_id(i))
            }
        };
        let own = self.abilities_of(s.source);
        let own = own.filter_map(|(o, i, a)| changer(a, i, || own_scope(o, i)));
        let own = own.filter(|(_, _, c)| c.of == Affected::This);
        let applies = |(from, i, c): Changer| {
            let open = guess && matches!(c.by, Adjust::Less { .. } | Adjust::LessLike(_));
            let scope = self.affects(&c.of, &from, s, open)?;
            let holds = |c: &Condition| {
                open && self.is_open_condition(c, s.source) || self.holds(c, &scope)
            };
            if !c.only_if.as_ref().is_none_or(holds) {
                return None;
            }
            let n = self.count(&c.times, &scope);
            (n > 0).then_some(((from, i, c), n))
        };
        own.chain(all.iter().cloned()).filter_map(applies).collect()
    }

    /// The increases, as additional parts of the cost. [CR 601.2f]
    pub(crate) fn increases(&self, all: &[Changer], s: &Scope, guess: bool) -> Vec<Cost> {
        let mut out = vec![];
        if s.paying == Paying::Cast {
            // The "commander tax". [CR 903.8]
            let two = Cost::Mana(ManaCost(vec![ManaSymbol::Generic(2)]));
            out.extend(std::iter::repeat_n(two, self.times_led(s.you, s.source)));
        }
        for ((from, _, c), n) in self.changes_for(all, s, guess) {
            if let Adjust::More(more) = &c.by {
                // Fixed now: "you" in them is the one with the ability.
                let scope = Scope { you: s.you, ..from };
                let fixed = more.iter().map(|c| match c {
                    Cost::Life(v) => Cost::Life(Value::N(self.value(v, &scope, None))),
                    other => other.clone(),
                });
                let fixed: Vec<_> = fixed.collect();
                out.extend(std::iter::repeat_n(fixed, n).flatten());
            }
        }
        out
    }
    /// [CR 118.7, 601.2f]
    pub(crate) fn reductions(&self, all: &[Changer], s: &Scope, guess: bool) -> Vec<Reduction> {
        let one = |((from, ability, c), n): (Changer, usize)| match &c.by {
            Adjust::Less { mana, colored_only, leaves_one } => {
                let mana = std::iter::repeat_n(&mana.0, n).flatten().copied().collect();
                let (colored_only, leaves_one) = (*colored_only, *leaves_one);
                let source = from.source;
                Some(Reduction { source, ability, mana: ManaCost(mana), colored_only, leaves_one })
            }
            Adjust::LessLike(r) => {
                let costs = self.refs(r, &from).into_iter().filter_map(Entity::object);
                let costs = costs.filter_map(|o| self.chars(o).mana_cost.clone());
                let one = |m: ManaSymbol| match m.as_reduction()[..] {
                    [only] => only,
                    _ => m,
                };
                let mana = costs.flat_map(|c| c.0).map(one).collect();
                let (source, mana) = (from.source, ManaCost(mana));
                Some(Reduction { source, ability, mana, colored_only: false, leaves_one: false })
            }
            _ => None,
        };
        self.changes_for(all, s, guess).into_iter().filter_map(one).collect()
    }
    /// "Each spell that would cost less than N mana costs N mana". Applied to the total
    /// cost after everything else. [CR 601.2f]
    pub(crate) fn least_mana(&self, all: &[Changer], s: &Scope, guess: bool) -> usize {
        let least = |((_, _, c), _): (Changer, usize)| match c.by {
            Adjust::AtLeast(n) => n as usize,
            _ => 0,
        };
        self.changes_for(all, s, guess).into_iter().map(least).max().unwrap_or(0)
    }

    /// The total cost at its cheapest, as far as it can be told. `more` is what makes it cost more.
    pub(crate) fn total_cost(
        &self,
        cost: &[Cost],
        more: &[Cost],
        changers: &Changers,
        s: &Scope,
    ) -> (Vec<Need>, Vec<Cost>) {
        let all = &changers.costs;
        if s.paying == Paying::Else {
            let (mut mana, others) = split_cost(cost, s.x as usize);
            if changers.any_mana {
                self.loosen(&mut mana, s);
            }
            return (mana, others);
        }
        let (mut mana, others) = split_cost(&[cost, more].concat(), s.x as usize);
        mana = least_left(&mana, self.reductions(all, s, true));
        pad(&mut mana, self.least_mana(all, s, true));
        if changers.any_mana {
            self.loosen(&mut mana, s);
        }
        (mana, others)
    }

    /// Mana spent as though it were of any color or type. This changes only what can be
    /// spent, so what was spent remains what it was. [CR 609.4b, 118.14]
    pub(crate) fn loosen(&self, mana: &mut [Need], s: &Scope) {
        for w in self.working(&[Has::AnyMana]) {
            let Ability::AnyMana { of, colors_only } = w.ability else { continue };
            let applies = w.you == s.you
                && of.as_ref().is_none_or(|of| self.affects(of, &w.scope(), s, false).is_some());
            for need in mana.iter_mut().filter(|_| applies) {
                let color = |t: &ManaType| *t != ManaType::Colorless || !colors_only;
                if let Need::Type(t) = need
                    && color(t)
                {
                    *need = Need::Like(*t);
                }
            }
        }
    }

    /// Whether this player has cast that many spells this turn.
    pub(crate) fn spells_cast(&self, p: PlayerId) -> usize {
        self.turn.cast.iter().filter(|(by, _)| *by == p).count()
    }
}

pub(crate) fn pad(mana: &mut Vec<Need>, least: usize) {
    mana.resize(mana.len().max(least), Need::Any);
}

fn changer(a: &Ability, i: usize, scope: impl FnOnce() -> Scope) -> Option<Changer> {
    if let Ability::CostChange(c) = a { Some((scope(), i, c.clone())) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    // "The player may apply them in any order." [CR 601.2f]
    #[test]
    fn the_order_of_reductions() {
        let less = |mana: &str, colored_only, leaves_one| Reduction {
            source: ObjId(1),
            ability: 0,
            mana: mana.parse().unwrap(),
            colored_only,
            leaves_one,
        };
        let cost = |s: &str| split_cost(&[Cost::Mana(s.parse().unwrap())], 0).0;
        let check = |from: &str, by: [Reduction; 2], matters, best: &str| {
            let mut mana = cost(from);
            assert_eq!(order_matters(&mana, &by), matters);
            cheapest(&mut mana, by.to_vec());
            assert_eq!(mana, cost(best));
        };
        // {3} to {1} to {0}, or {3} to {1} to {1}.
        check("{3}", [less("{2}", false, false), less("{2}", false, true)], true, "{0}");
        check("{5}", [less("{2}", false, false), less("{2}", false, true)], false, "{1}");
        // The {W} is taken off by one and generic mana by the other, or {W} by both.
        check("{1}{W}", [less("{W}", false, false), less("{W}", true, false)], true, "{0}");
        check("{1}{W}", [less("{1}", false, false), less("{W}", true, false)], false, "{0}");
    }
}
