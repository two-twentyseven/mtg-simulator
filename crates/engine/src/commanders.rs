//! Commanders: cards that begin the game in the command zone. CR 903. Which ones a deck can have
//! is for whoever checks decks.

use crate::{
    card::CardDef,
    event::{Event, MoveCause, simple_move},
    state::*,
    types::{CardId, CardType, Color, ColorSet, Entity, Flag, ManaCost, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The kinds of games in which decks have commanders. [CR 903.1, 903.12a]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum CommanderGame {
    Commander,
    Brawl,
}

/// A card designated as the commander of a deck. [CR 903.3]
#[derive(Clone, Debug)]
pub struct Leader {
    pub card: Arc<CardDef>,
    /// The color chosen for it before the game begins, if it has an ability that asks for one.
    /// [CR 607.2p, 903.4b]
    pub color: Option<Color>,
}
impl From<Arc<CardDef>> for Leader {
    fn from(card: Arc<CardDef>) -> Self {
        Leader { card, color: None }
    }
}

/// How much combat damage from one commander is too much. [CR 903.10a]
const TOO_MUCH: u32 = 21;

/// A commander, by the player whose deck it is of and its number among theirs, whoever owns it later.
/// What is known of it is kept under this and not under its `CardId`, because a sampled game exchanges
/// the cards that nobody can see. [CR 407.3, 903.3]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct LeaderId(u16);

impl LeaderId {
    pub(crate) fn new(of: PlayerId, number: usize) -> Self {
        LeaderId(u16::from(of.0) << 8 | number as u16)
    }
    pub(crate) fn of(self) -> PlayerId {
        PlayerId((self.0 >> 8) as u8)
    }
}

/// The colors of the mana symbols on a card, of its color indicator, and of what defines its
/// colors, on all of its faces. [CR 903.4, 903.4c, 903.4d, 903.4e]
pub fn color_identity(card: &CardDef) -> ColorSet {
    use serde_json::Value;
    fn named(v: &Value, out: &mut ColorSet) {
        match v {
            Value::String(name) => {
                let is = |c: &&Color| format!("{c:?}") == *name;
                out.extend(<Color as Flag>::ALL.iter().find(is).copied());
            }
            Value::Array(all) => all.iter().for_each(|v| named(v, out)),
            Value::Object(all) => all.values().for_each(|v| named(v, out)),
            _ => {}
        }
    }
    fn visit(v: &Value, defines: bool, out: &mut ColorSet) {
        match v {
            Value::String(s) if s.starts_with('{') => {
                let mana = s.parse::<ManaCost>().map_or(ColorSet::EMPTY, |m| m.colors());
                out.extend(mana.iter());
            }
            Value::Array(all) => all.iter().for_each(|v| visit(v, defines, out)),
            Value::Object(all) => {
                // "Each type of unspent mana you have" has no mana symbols.
                let doubles = all.get("count").is_some_and(|n| n.get("Unspent").is_some());
                for (key, v) in all {
                    match &**key {
                        "choices" if doubles => {}
                        // What has mana symbols in the text of a card.
                        "AddMana" | "AddManaTo" | "These" | "ManaSpent" | "color_indicator"
                        | "circled" => named(v, out),
                        "Colors" if defines => named(v, out),
                        _ => visit(v, defines || key == "Defines", out),
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = ColorSet::EMPTY;
    visit(&serde_json::to_value(card).expect("it can be written"), false, &mut out);
    out
}

impl Config {
    /// How much life each of so many players starts with.
    /// For a team that shares it, that is the life total of the team.
    /// [CR 103.4, 103.4a, 103.4c, 103.4d, 119.1, 119.1a, 119.1c, 119.1d, 810.4, 810.11, 903.7, 903.12f]
    pub fn life(&self, players: usize) -> i32 {
        self.starting_life.unwrap_or(match self.commander {
            None if self.shared_life => 30 + 15 * self.more_heads(),
            None => 20,
            Some(CommanderGame::Commander) => 40,
            Some(CommanderGame::Brawl) => 25 + 5 * i32::from(players > 2),
        })
    }
}

impl Game {
    /// The commanders among the cards that represent this object. A copy of one isn't one itself.
    /// [CR 903.3, 903.3b, 903.3c, 903.3d]
    pub(crate) fn commanders_in(&self, o: &Object) -> Vec<LeaderId> {
        let of = |kind: &ObjKind| match kind {
            ObjKind::Card(c) => self.card(*c).leads,
            _ => None,
        };
        match &o.kind {
            _ if self.config.commander.is_none() => vec![],
            ObjKind::Merged(_) => self.parts(o).iter().filter_map(|p| of(&p.kind)).collect(),
            kind => of(kind).into_iter().collect(),
        }
    }
    pub(crate) fn leads(&self, kind: &ObjKind) -> bool {
        matches!(kind, ObjKind::Card(c) if self.card(*c).leads.is_some())
    }
    pub(crate) fn is_commander(&self, o: ObjId) -> bool {
        !self.commanders_in(self.obj(o)).is_empty()
    }
    /// The objects that are commanders of this player, in whatever zone. [CR 903.3e]
    pub(crate) fn commanders_of(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + use<'_> {
        let any = self.config.commander.is_some();
        let all = any.then(|| self.objects.iter()).into_iter().flatten();
        all.filter(move |o| o.owner == p && self.is_commander(o.id)).map(|o| o.id)
    }
    /// The commanders of a player's deck, wherever they are, in the order of their numbers.
    /// Even if somebody else owns them now. [CR 407.3]
    pub(crate) fn leaders(&self, p: PlayerId) -> Vec<&Card> {
        let mut all: Vec<_> =
            self.cards.iter().filter(|c| c.leads.is_some_and(|l| l.of() == p)).collect();
        all.sort_by_key(|c| c.leads);
        all
    }
    /// The colors that a deck's commanders stand for together, unless it has none.
    /// [CR 702.124c, 903.4, 903.4a, 903.4f]
    pub(crate) fn identity(&self, p: PlayerId) -> Option<ColorSet> {
        let each: Vec<_> = self.leaders(p).iter().map(|c| c.identity).collect();
        (!each.is_empty()).then(|| each.iter().flat_map(|c| c.iter()).collect())
    }

    /// The color identity of a card, as established before the game. [CR 903.4a]
    pub(crate) fn identity_of(&self, o: ObjId) -> ColorSet {
        match &self.obj(o).kind {
            ObjKind::Card(c) => self.card(*c).identity,
            _ => ColorSet::EMPTY,
        }
    }
    /// Whether a card from outside the game may be brought into it at all. In a Commander game it
    /// has to fit the deck. [CR 702.139d, 903.11, 903.11a]
    pub(crate) fn may_come_in(&self, o: &Object) -> bool {
        let ObjKind::Card(card) = &o.kind else { return true };
        // Conspiracies can only be put into the command zone before the game. [CR 315.3]
        if self.stays_in_command_zone(&o.kind) {
            return false;
        }
        if self.config.commander.is_none() || o.zone != Zone::Outside {
            return true;
        }
        let new = self.card(*card);
        let fits = |all: ColorSet| new.identity.iter().all(|c| all.contains(c));
        let same = |other: &CardId| {
            let other = &self.card(*other).printed;
            new.printed.names().any(|n| other.names().any(|m| m == n))
        };
        let within = |o: &&Object| o.zone != Zone::Outside;
        let mut theirs = self.objects.iter().filter(|x| x.owner == o.owner).filter(within);
        // The deck that a subgame begins with is what the library was. [CR 730.1b]
        let began = |c: &&crate::state::Card| c.owner == o.owner && !c.from_outside;
        let deck = self.cards.iter().filter(began).filter(|_| self.main.is_none());
        let named =
            |c: &crate::state::Card| new.printed.names().any(|n| c.printed.names().any(|m| m == n));
        self.identity(o.owner).is_none_or(fits)
            && !deck.into_iter().any(named)
            && !theirs.any(|x| match &x.kind {
                ObjKind::Card(c) => same(c),
                ObjKind::Merged(_) => self.parts(x).iter().any(|part| match &part.kind {
                    ObjKind::Card(c) => same(c),
                    _ => false,
                }),
                _ => false,
            })
    }

    /// Each player puts their commanders from their deck into the command zone.
    /// [CR 103.2c, 903.6]
    pub(crate) fn set_out(&self) -> Vec<Event> {
        let decks = self.apnap().flat_map(|p| &self.player(p).library);
        let leads = decks.filter(|o| self.is_commander(**o));
        leads.map(|o| simple_move(*o, Zone::Command, MoveCause::Effect)).collect()
    }

    /// The commanders that `p` may cast from the command zone. A land can't be cast.
    /// [CR 305.9, 903.8]
    pub(crate) fn castable_leaders(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + use<'_> {
        let there = self.command.iter().copied();
        there.filter(move |o| self.is_castable_leader(p, *o))
    }
    pub(crate) fn is_castable_leader(&self, p: PlayerId, card: ObjId) -> bool {
        let o = self.obj(card);
        o.zone == Zone::Command
            && o.owner == p
            && self.is_commander(card)
            && !self.chars(card).is(CardType::Land)
    }
    /// How often `p` has cast this from the command zone, if that is where they cast it from now.
    /// [CR 702.124d, 903.8]
    pub(crate) fn times_led(&self, p: PlayerId, spell: ObjId) -> usize {
        let o = self.obj(spell);
        let from = o.announced.as_ref().and_then(|a| a.cast_from).filter(|_| o.zone == Zone::Stack);
        if from.unwrap_or(o.zone) != Zone::Command {
            return 0;
        }
        let casts = &self.player(p).casts;
        let of = |c: &LeaderId| casts.get(c).map_or(0, |n| *n as usize);
        self.commanders_in(o).iter().map(of).sum()
    }
    /// It has been cast. [CR 903.8]
    pub(crate) fn note_leader_cast(&mut self, p: PlayerId, spell: ObjId) {
        let o = self.obj(spell);
        if o.announced.as_ref().and_then(|a| a.cast_from) == Some(Zone::Command) {
            for c in self.commanders_in(o) {
                *self.players[p.index()].casts.entry(c).or_default() += 1;
            }
        }
    }
    /// Combat damage by commanders counts for the whole game. [CR 702.124d, 903.10a]
    pub(crate) fn note_leader_damage(&mut self, source: ObjId, p: PlayerId, amount: u32) {
        for c in self.commanders_in(self.obj(source)) {
            *self.players[p.index()].dealt_by.entry(c).or_default() += amount;
        }
    }
    /// [CR 104.3j, 704.6c, 903.10a, 903.12h]
    pub(crate) fn is_overrun(&self, p: PlayerId) -> bool {
        self.config.commander == Some(CommanderGame::Commander)
            && self.player(p).dealt_by.values().any(|n| *n >= TOO_MUCH)
    }

    /// The commanders of `p` that have been put into a graveyard or into exile since state-based
    /// actions were last performed. If they can't tell that it is there, they aren't asked.
    /// [CR 704.6d, 903.9, 903.9a]
    pub(crate) fn fallen(&self, p: PlayerId) -> Vec<Entity> {
        if self.config.commander.is_none() {
            return vec![];
        }
        let there = self.player(p).graveyard.iter().chain(&self.exile);
        let fallen = there.filter(|o| {
            let o = self.obj(**o);
            o.owner == p && o.fallen && o.known_by.contains(p)
        });
        fallen.map(|o| Entity::Object(*o)).collect()
    }
    /// They have had their chance. [CR 903.9a]
    pub(crate) fn settle_fallen(&mut self) {
        if self.config.commander.is_none() {
            return;
        }
        let there = self.players.iter().flat_map(|p| &p.graveyard).chain(&self.exile);
        let fallen: Vec<_> = there.copied().filter(|o| self.obj(*o).fallen).collect();
        for o in fallen {
            self.objects.get_mut(o).fallen = false;
        }
    }
}
