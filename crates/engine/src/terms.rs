//! Words the rules define for use on cards. CR 700.

use crate::{
    actions::Act,
    card::Ability,
    event::Event,
    state::{Announced, Game, Zone},
    types::{CardType, Color, ColorSet, ObjId, PlayerId, Supertype},
    view::Chars,
};

impl Chars {
    /// [CR 700.6]
    pub(crate) fn is_historic(&self) -> bool {
        self.supertypes.contains(Supertype::Legendary)
            || self.is(CardType::Artifact)
            || self.is_a("Saga")
    }
    /// [CR 700.12]
    pub(crate) fn is_outlaw(&self) -> bool {
        ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"].iter().any(|t| self.is_a(t))
    }
    /// [CR 700.16]
    pub(crate) fn is_worthy(&self) -> bool {
        self.is(CardType::Creature)
            && self.supertypes.contains(Supertype::Legendary)
            && !self.is_a("Villain")
            && (self.colors.contains(Color::Red) || self.colors.contains(Color::White))
    }
}

impl Game {
    /// How many mana symbols in the costs of a player's permanents have one of these colors. What
    /// adds to that does so even if it loses its abilities, as this comes before such effects.
    /// [CR 700.5, 700.5a]
    pub(crate) fn devotion(&self, p: PlayerId, to: ColorSet) -> i32 {
        let theirs = self.battlefield.iter().filter(|o| self.obj(**o).controller == Some(p));
        let each = |o: &ObjId| {
            let cost = self.chars(*o).mana_cost.iter().flat_map(|c| &c.0);
            let symbols = cost.filter(|m| m.colors().iter().any(|c| to.contains(c))).count();
            let more = |a: &&Ability| matches!(a, Ability::MoreDevotion);
            symbols + self.copiable(*o).abilities.iter().filter(more).count()
        };
        theirs.map(each).sum::<usize>() as i32
    }
    /// The most of a Cleric, a Rogue, a Warrior, and a Wizard that different creatures of theirs
    /// can be. [CR 700.8, 700.8a, 700.8b]
    pub(crate) fn party(&self, p: PlayerId) -> i32 {
        fn most(left: &[&str], from: &[&Chars]) -> i32 {
            let Some((role, left)) = left.split_first() else { return 0 };
            let without = most(left, from);
            let as_that = from.iter().enumerate().filter(|(_, c)| c.is_a(role)).map(|(i, _)| {
                let others = [&from[..i], &from[i + 1..]].concat();
                1 + most(left, &others)
            });
            as_that.max().unwrap_or(0).max(without)
        }
        let roles = ["Cleric", "Rogue", "Warrior", "Wizard"];
        let theirs = self.battlefield.iter().filter(|o| self.obj(**o).controller == Some(p));
        let theirs = theirs.map(|o| self.chars(*o)).filter(|c| c.is(CardType::Creature));
        // Four who can be the same things are as good as any number of them.
        let mut from: Vec<&Chars> = vec![];
        for c in theirs {
            let can = |c: &Chars| roles.map(|r| c.is_a(r));
            let alike = from.iter().filter(|x| can(x) == can(c)).count();
            if can(c).contains(&true) && alike < roles.len() {
                from.push(c);
            }
        }
        most(&roles, &from)
    }
    /// Whether it is, or was as it left the battlefield. [CR 700.9]
    pub(crate) fn is_modified(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if let Some(d) = &o.departed {
            return d.modified;
        }
        let on_it = self.battlefield.iter().filter(|x| self.obj(**x).attached == Some(id.into()));
        o.zone == Zone::Battlefield
            && (!o.counters.is_empty()
                || on_it.into_iter().any(|x| {
                    let c = self.chars(*x);
                    c.is_a("Equipment") || c.is_a("Aura") && self.obj(*x).controller == o.controller
                }))
    }
    /// What a player does, besides that, by casting or activating something or by putting an
    /// ability on the stack, which is `obj` now. [CR 700.13, 700.17]
    pub(crate) fn deeds(&self, player: PlayerId, obj: ObjId, a: &Announced) -> Vec<Event> {
        let did = |act, player| {
            let what = vec![obj];
            Event::Did { act, player, what, to: None, amount: 1 }
        };
        // As they last were, if they have been used for the cost since.
        let mut targets = a.parts.iter().flat_map(|p| p.targets.iter().flatten());
        let crime =
            targets.any(|e| self.is_against(player, e)).then(|| did(Act::CommitCrime, player));
        let chooser = a.slots.get("chooser").and_then(|v| v.first()?.player());
        let dilemma =
            (!a.modes.is_empty()).then(|| did(Act::FaceDilemma, chooser.unwrap_or(player)));
        crime.into_iter().chain(dilemma).collect()
    }
}
