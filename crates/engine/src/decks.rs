//! Whether a deck follows the rules of deck construction. CR 100.2, 100.4, 903.5, 903.12, 903.13.
//!
//! Games don't ask: experiments can be played with any cards. What a format bans or restricts isn't
//! in the rules.

use crate::{
    Leader,
    card::{Ability, CardDef, Filter, Keyword, Modify},
    commanders::CommanderGame,
    eval::Scope,
    game::{Deck, GameBuilder},
    state::*,
    types::{CardType, Color, ColorSet, ObjId, PlayerId, Supertype},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// What a deck is for.
#[derive(Clone, Debug)]
pub enum Format {
    /// [CR 100.2a, 100.4a, 100.5]
    Constructed,
    /// Made from these cards and basic lands. [CR 100.2b, 100.4b, 905.1d]
    Limited { pool: Vec<Arc<CardDef>> },
    /// [CR 903.5]
    Commander,
    /// [CR 903.12c, 903.12d, 903.12e]
    Brawl,
    /// Made from these cards and basic lands, after a draft with some of these boosters.
    /// [CR 903.13e, 903.13f]
    CommanderDraft { pool: Vec<Arc<CardDef>>, boosters: Vec<Boosters> },
}

/// Draft boosters that make a difference for the decks. [CR 903.13e, 903.13f]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Boosters {
    CommanderLegends,
    CommanderMasters,
    BattleForBaldursGate,
}

/// An ability that changes the rules for making decks. [CR 113.6n]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeckRule {
    /// "[This] can be your commander." [CR 903.3a]
    CanBeCommander,
    /// "A deck can have any number of cards named [this]", or up to so many.
    Copies(Option<u32>),
    /// "Remove this card from your deck before playing if you're not playing for ante." [CR 407.3]
    OnlyForAnte,
    // The rest only counts for a commander. [CR 903.5e]
    /// "A deck with this commander can have [these] cards of any color identity."
    AnyIdentity(Vec<Filter>),
    /// "The color identity of [these] cards in your deck can include one color of your choice not in
    /// your commander's color identity."
    OneMoreColor(Vec<Filter>),
    /// "A deck with this commander has no maximum deck size."
    NoMaximum,
    /// "Your minimum deck size is reduced by [this many]." [CR 315.5a]
    FewerCards(u32),
}

/// What is wrong with a planar deck that so many players use together. [CR 901.15a]
pub fn check_communal_planes(planes: &[Arc<CardDef>], players: usize) -> Vec<String> {
    planar_deck(planes, (10 * players).min(40), 2 * players)
}
fn planar_deck(planes: &[Arc<CardDef>], least: usize, most: usize) -> Vec<String> {
    let mut out = vec![];
    let n = planes.len();
    if n < least {
        out.push(format!("a planar deck needs {least} cards and this one has {n}"));
    }
    let n = planes.iter().filter(|c| c.types.contains(CardType::Phenomenon)).count();
    if n > most {
        out.push(format!("a planar deck can have {most} phenomena and this one has {n}"));
    }
    let twice = count(planes).into_iter().filter(|(_, n)| *n > 1);
    out.extend(twice.map(|(name, n)| format!("{n} {name} in the planar deck, and there can be 1")));
    out
}

/// The one deck that is looked at.
const OWNER: PlayerId = PlayerId(0);

/// The name that counts. [CR 100.2a, 201.3b]
fn name(card: &CardDef) -> &Arc<str> {
    card.same_as.as_ref().unwrap_or(&card.name)
}
fn is_basic(card: &CardDef) -> bool {
    card.supertypes.contains(Supertype::Basic) && card.types.contains(CardType::Land)
}
pub(crate) fn rules(card: &CardDef) -> impl Iterator<Item = &DeckRule> {
    card.abilities.iter().filter_map(|a| match a {
        Ability::DeckRule(r) => Some(r),
        _ => None,
    })
}
/// The colors of mana that its basic land types let a card make, on any face. [CR 903.5d]
fn makes(card: &CardDef) -> ColorSet {
    let other = card.other.as_deref().and_then(|o| o.def());
    let types = [Some(card), other].into_iter().flatten().flat_map(|c| &c.subtypes);
    types.filter_map(|t| t.basic_land_color()).collect()
}
fn count<'a>(cards: impl IntoIterator<Item = &'a Arc<CardDef>>) -> BTreeMap<Arc<str>, usize> {
    let mut out = BTreeMap::new();
    for c in cards {
        *out.entry(name(c).clone()).or_default() += 1;
    }
    out
}

/// Everything that is wrong with a deck, or nothing.
pub fn problems(deck: &Deck, format: &Format) -> Vec<String> {
    let mut check = Check { deck, format, out: vec![] };
    check.size();
    check.copies();
    check.sideboard();
    check.supplementary();
    check.ante();
    match format {
        Format::Constructed | Format::Limited { .. } if deck.commanders.is_empty() => {}
        Format::Constructed | Format::Limited { .. } => {
            check.out.push("only Commander decks have commanders".into());
        }
        _ => check.commanders(),
    }
    check.out
}

/// The same for the decks of a team that was made from one card pool. A card that no deck uses can be
/// in the sideboard of any of them. [CR 100.4c, 100.4d]
pub fn team_problems(decks: &[Deck], pool: Vec<Arc<CardDef>>) -> Vec<String> {
    let format = &Format::Limited { pool };
    let mut out = vec![];
    for (i, deck) in decks.iter().enumerate() {
        let mut check = Check { deck, format, out: vec![] };
        check.size();
        check.supplementary();
        out.extend(check.out.into_iter().map(|e| format!("deck {}: {e}", i + 1)));
    }
    let mut all = Check { deck: &crate::teams::together(decks), format, out };
    all.copies();
    all.sideboard();
    all.out
}

struct Check<'a> {
    deck: &'a Deck,
    format: &'a Format,
    out: Vec<String>,
}

impl Check<'_> {
    fn leaders(&self) -> impl Iterator<Item = &Arc<CardDef>> {
        self.deck.commanders.iter().map(|l| &l.card)
    }
    /// What is allowed because of the commanders. [CR 903.5e]
    fn led_by(&self) -> impl Iterator<Item = &DeckRule> {
        self.leaders().flat_map(|c| rules(c))
    }

    /// [CR 100.2a, 100.2b, 702.124b, 903.5a, 903.12d, 903.13f]
    fn size(&mut self) {
        let n = self.deck.main.len() + self.deck.commanders.len();
        let (least, exact) = match self.format {
            Format::Constructed => (60, false),
            Format::Limited { .. } => (40, false),
            Format::Commander => (100, true),
            Format::Brawl => (60, true),
            Format::CommanderDraft { .. } => (60, false),
        };
        let fewer = self.deck.sideboard.iter().flat_map(|c| rules(c)).map(|r| match r {
            DeckRule::FewerCards(n) => *n as usize,
            _ => 0,
        });
        let least = least - fewer.sum::<usize>().min(least);
        if n < least {
            self.out.push(format!("a deck needs {least} cards and this one has {n}"));
        } else if n > least && exact && !self.led_by().any(|r| *r == DeckRule::NoMaximum) {
            self.out.push(format!("a deck can have no more than {least} cards and has {n}"));
        }
    }

    /// How many cards of a name there can be. [CR 100.2a, 100.2b, 201.3b, 903.5b, 903.13e, 903.13f]
    fn copies(&mut self) {
        let Deck { main, sideboard, attractions, commanders, .. } = self.deck;
        let leaders = || commanders.iter().map(|l| &l.card);
        let cards = || main.iter().chain(sideboard).chain(leaders());
        let used = count(cards().filter(|c| !is_basic(c)));
        let most = match self.format {
            Format::Constructed => 4,
            Format::Commander | Format::Brawl => 1,
            Format::Limited { pool } | Format::CommanderDraft { pool, .. } => {
                let there = count(pool);
                let leads = count(leaders());
                let extra = |name: &str| match self.format {
                    Format::CommanderDraft { boosters, .. } => {
                        let has = |b| boosters.contains(&b);
                        let free = match name {
                            "The Prismatic Piper" => {
                                has(Boosters::CommanderLegends) || has(Boosters::CommanderMasters)
                            }
                            "Faceless One" => has(Boosters::BattleForBaldursGate),
                            _ => false,
                        };
                        if free { leads.get(name).copied().unwrap_or(0).min(2) } else { 0 }
                    }
                    _ => 0,
                };
                let mut used = used;
                for (name, n) in count(attractions) {
                    *used.entry(name).or_default() += n;
                }
                for (name, n) in &used {
                    let most = there.get(name).copied().unwrap_or(0) + extra(name);
                    if *n > most {
                        self.out.push(format!("{n} {name}, and {most} in the card pool"));
                    }
                }
                return;
            }
        };
        for (what, n) in used {
            let of_it = |c: &&Arc<CardDef>| *name(c) == what;
            let card = cards().find(of_it).expect("it was counted");
            let own = rules(card).find_map(|r| match r {
                DeckRule::Copies(n) => Some(n.map_or(usize::MAX, |n| n as usize)),
                _ => None,
            });
            let most = own.unwrap_or(most);
            if n > most {
                self.out.push(format!("{n} {what}, and there can be {most}"));
            }
        }
    }

    /// No format is played for ante. [CR 407.1, 407.3]
    fn ante(&mut self) {
        let all = self.deck.main.iter().chain(&self.deck.sideboard);
        let all = all.chain(self.deck.commanders.iter().map(|l| &l.card));
        for (name, _) in count(all.filter(|c| c.is_for_ante())) {
            self.out.push(format!("{name} is only for games that are played for ante"));
        }
    }

    /// [CR 100.4a, 100.4b, 103.2a, 702.139b, 903.5f]
    fn sideboard(&mut self) {
        let side = &self.deck.sideboard;
        let limited = matches!(self.format, Format::Limited { .. } | Format::CommanderDraft { .. });
        if !limited && side.iter().any(|c| c.types.contains(CardType::Conspiracy)) {
            self.out.push("conspiracies are only for limited play".into()); // [CR 315.1]
        }
        match self.format {
            Format::Constructed => {
                if side.len() > 15 {
                    let n = side.len();
                    self.out.push(format!("a sideboard can have 15 cards and this one has {n}"));
                }
            }
            Format::Limited { pool } => {
                let used = count(self.deck.main.iter().chain(side).chain(&self.deck.attractions));
                let basic =
                    |name: &str| pool.iter().any(|c| **self::name(c) == *name && is_basic(c));
                for (name, n) in count(pool) {
                    let there = used.get(&name).copied().unwrap_or(0);
                    if there < n && !basic(&name) {
                        let n = n - there;
                        self.out
                            .push(format!("{n} {name} of the card pool isn't in the sideboard"));
                    }
                }
            }
            // The one card that can come from outside the game without an effect is a companion.
            _ => {
                let is_companion = |c: &Arc<CardDef>| {
                    c.abilities.iter().any(|a| matches!(a, Ability::Companion { .. }))
                };
                if side.len() > 1 || !side.iter().all(is_companion) {
                    self.out.push("there are no sideboards, only a companion".into());
                }
            }
        }
    }

    /// [CR 901.3]
    fn planes(&mut self) {
        if !self.deck.planes.is_empty() {
            self.out.extend(planar_deck(&self.deck.planes, 10, 2));
        }
    }

    /// Attraction decks and sticker sheets, for those who have any.
    /// [CR 123.2a, 123.2b, 718.2a, 718.2b]
    fn supplementary(&mut self) {
        self.planes();
        let limited = matches!(self.format, Format::Limited { .. } | Format::CommanderDraft { .. });
        let Deck { attractions, schemes, stickers, .. } = self.deck;
        let least = if limited { 3 } else { 10 };
        if !attractions.is_empty() && attractions.len() < least {
            let n = attractions.len();
            self.out.push(format!("an Attraction deck needs {least} cards and this one has {n}"));
        }
        if !limited {
            for (name, n) in count(attractions).into_iter().filter(|(_, n)| *n > 1) {
                self.out.push(format!("{n} {name} in the Attraction deck, and there can be 1"));
            }
        }
        // [CR 904.3, 904.13d]
        let commander = !self.deck.commanders.is_empty();
        let (least, most) = if commander { (10, 1) } else { (20, 2) };
        if !schemes.is_empty() && schemes.len() < least {
            let n = schemes.len();
            self.out.push(format!("a scheme deck needs {least} cards and this one has {n}"));
        }
        for (name, n) in count(schemes).into_iter().filter(|(_, n)| *n > most) {
            self.out.push(format!("{n} {name} in the scheme deck, and there can be {most}"));
        }
        let n = stickers.len();
        if limited && n > 3 {
            self.out.push(format!("up to 3 sticker sheets are chosen, not {n}"));
        } else if !limited && n > 0 {
            if n < 10 {
                self.out.push(format!("there have to be 10 sticker sheets and there are {n}"));
            }
            let mut names: Vec<_> = stickers.iter().map(|s| &s.name).collect();
            names.sort();
            if names.windows(2).any(|w| w[0] == w[1]) {
                self.out.push("each sticker sheet has to be different".into());
            }
        }
    }

    /// The commanders, and what can be in a deck with them.
    /// [CR 702.124a, 702.124g, 903.3, 903.4b, 903.5, 903.5c, 903.5d, 903.12c, 903.12e]
    fn commanders(&mut self) {
        let leaders = &self.deck.commanders;
        if leaders.is_empty() || leaders.len() > 2 {
            self.out.push(format!(
                "a deck has one commander, or two that go together, not {}",
                leaders.len()
            ));
            return;
        }
        // The engine knows best what the cards are like before the game.
        let config = Config { commander: Some(CommanderGame::Commander), ..Config::default() };
        let mut g = GameBuilder::new(config, 2).start_at(OWNER, Step::Upkeep, 1);
        g = g.deck(OWNER, self.deck.main.iter().cloned());
        g = g.sideboard(OWNER, self.deck.sideboard.iter().cloned());
        for l in leaders {
            g = g.commander(OWNER, l.clone());
        }
        let g = match g.build() {
            Ok(g) => g,
            Err(e) => return self.out.push(e),
        };
        self.designation(&g);
        self.identity(&g);
    }

    fn designation(&mut self, g: &Game) {
        let ids = g.command();
        for (l, id) in self.deck.commanders.iter().zip(ids) {
            let chooses = |a: &Ability| {
                matches!(a, Ability::Static(s) if s.does.contains(&Modify::CommanderColor))
                    || matches!(a, Ability::Defines(d) if d.contains(&Modify::CommanderColor))
            };
            let name = &l.card.name;
            match (l.card.abilities.iter().any(chooses), l.color) {
                (true, None) => self.out.push(format!("a color has to be chosen for {name}")),
                (false, Some(_)) => self.out.push(format!("no color is chosen for {name}")),
                _ => {}
            }
            // Faceless One is a Background too, and chooses one itself. [CR 702.124k]
            let chooses = |o: &ObjId| g.chars(*o).with(Keyword::ChooseABackground);
            let can = match is_background(g, *id) {
                true => ids.iter().any(chooses),
                false => self.can_lead(g, *id, &l.card),
            };
            if !can {
                self.out.push(format!("{name} can't be a commander"));
            }
        }
        if let [a, b] = ids
            && !self.go_together(g, (*a, &self.deck.commanders[0]), (*b, &self.deck.commanders[1]))
        {
            let names = self.leaders().map(|c| &*c.name).collect::<Vec<_>>().join(" and ");
            self.out.push(format!("{names} can't be commanders together"));
        }
    }

    /// Whether it can be a commander by itself. [CR 903.3, 903.3a, 903.12c]
    fn can_lead(&self, g: &Game, id: ObjId, card: &CardDef) -> bool {
        let c = g.chars(id);
        // Its power and toughness come from the box of a station symbol.
        let boxed = |a: &Ability| {
            let sizes = |m: &Modify| matches!(m, Modify::Base { .. });
            matches!(a, Ability::Static(s) if s.does.iter().any(sizes))
        };
        let is_kind = c.is(CardType::Creature)
            || c.is_a("Vehicle")
            || c.is_a("Spacecraft") && card.abilities.iter().any(boxed)
            || c.is(CardType::Planeswalker) && matches!(self.format, Format::Brawl);
        c.supertypes.contains(Supertype::Legendary) && is_kind
            || rules(card).any(|r| *r == DeckRule::CanBeCommander)
    }

    /// Whether some partner ability allows these two. They can't be mixed.
    /// [CR 702.124a, 702.124f, 702.124g, 702.124h, 702.124i, 702.124j, 702.124k, 702.124m]
    fn go_together(&self, g: &Game, a: (ObjId, &Leader), b: (ObjId, &Leader)) -> bool {
        let has = |l: &Leader, k| l.card.abilities.contains(&Ability::Keyword(k));
        // [CR 903.13f]
        let masters = matches!(self.format, Format::CommanderDraft { boosters, .. }
            if boosters.contains(&Boosters::CommanderMasters));
        let partner = |(id, l): (ObjId, &Leader)| {
            let plain = || g.identity_of(id).len() <= 1 && self.can_lead(g, id, &l.card);
            has(l, Keyword::Partner) || masters && plain()
        };
        let same = [
            Keyword::CharacterSelect,
            Keyword::FatherAndSon,
            Keyword::FriendsForever,
            Keyword::Survivors,
        ];
        let with = |l: &Leader, other: &Leader| {
            l.card.abilities.iter().any(|a| {
                matches!(a, Ability::Named(n) if n.word == Keyword::PartnerWith
                    && n.what.contains(&Filter::Named(other.card.name.clone())))
            })
        };
        let either = |f: &dyn Fn(&Leader, ObjId) -> bool| f(a.1, b.0) || f(b.1, a.0);
        partner(a) && partner(b)
            || same.into_iter().any(|k| has(a.1, k) && has(b.1, k))
            || with(a.1, b.1) && with(b.1, a.1)
            || either(&|l, other| has(l, Keyword::ChooseABackground) && is_background(g, other))
            || either(&|l, other| has(l, Keyword::DoctorsCompanion) && is_the_doctor(g, other))
    }

    /// [CR 903.4b, 903.5c, 903.5d, 903.5e, 903.11a, 903.12e]
    fn identity(&mut self, g: &Game) {
        let own = g.identity(OWNER).unwrap_or_default();
        let s = Scope::new(g.command()[0], OWNER);
        let any: Vec<_> = self.led_by().cloned().collect();
        let mut more = ColorSet::EMPTY;
        let mut wrong = BTreeMap::new();
        let mut basics = ColorSet::EMPTY;
        let player = g.player(OWNER);
        for id in player.library.iter().chain(&player.outside) {
            let ObjKind::Card(card) = g.obj(*id).kind else { continue };
            let card = &g.card(card).def;
            // What applies to the deck doesn't apply to a companion. [CR 903.11a]
            let inside = g.obj(*id).zone == Zone::Library;
            let fits = |what: &Vec<Filter>| inside && g.has_qualities((*id).into(), what, &s);
            if any.iter().any(|r| matches!(r, DeckRule::AnyIdentity(what) if fits(what))) {
                continue;
            }
            let other =
                |all: ColorSet| all.iter().filter(|c| !own.contains(*c)).collect::<ColorSet>();
            let mut outside = other(g.identity_of(*id));
            if any.iter().any(|r| matches!(r, DeckRule::OneMoreColor(what) if fits(what))) {
                more = more.union(std::mem::take(&mut outside));
            }
            let land = other(makes(card));
            if is_basic(card) && own.is_empty() && matches!(self.format, Format::Brawl) {
                basics = basics.union(land);
            } else if !outside.is_empty() || !land.is_empty() {
                wrong.insert(card.name.clone(), outside.union(land));
            }
        }
        for (name, colors) in wrong {
            let colors: Vec<_> = colors.iter().map(|c: Color| format!("{c:?}")).collect();
            let colors = colors.join(" and ");
            self.out.push(format!("{name} is {colors}, and the commander isn't"));
        }
        if more.len() > 1 {
            self.out.push("only one more color is allowed".into());
        }
        if basics.len() > 1 {
            self.out.push("basic lands of only one type are allowed".into());
        }
    }
}

/// "A legendary Background enchantment card." [CR 702.124k]
fn is_background(g: &Game, id: ObjId) -> bool {
    let c = g.chars(id);
    c.supertypes.contains(Supertype::Legendary)
        && c.is(CardType::Enchantment)
        && c.is_a("Background")
}
/// "A legendary Time Lord Doctor creature card that has no other creature types." [CR 702.124m]
fn is_the_doctor(g: &Game, id: ObjId) -> bool {
    let c = g.chars(id);
    let mut types: Vec<_> = c.subtypes.iter().map(|t| t.name()).collect();
    types.sort();
    c.supertypes.contains(Supertype::Legendary)
        && c.is(CardType::Creature)
        && types == ["Doctor", "Time Lord"]
}
