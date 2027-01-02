//! What strong players work out in their heads, as numbers for the network (`docs/BOT.md`, 25): who is faster, what
//! an attack or a block leads to, what mana is left over, and how likely it is that something unseen is there.
//!
//! None of it says what to do. It comes from what the player may know: their own list of cards gives exact chances for
//! what they draw, and what people's decks have in them (`data/prior.json`) says what an unknown card may be.

use crate::playbook::does;
use mtg_engine::{
    Game,
    commanders::color_identity,
    decision::{Choice, Decision, Pick},
    keywords::Keyword,
    observe::{ObjectView, Observation},
    state::Zone,
    types::{CardType, Color, Entity, ObjId, PlayerId},
    view::Chars,
};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// How many numbers there are about the game, and about each option.
pub const THINK: usize = 74;
pub const WEIGH: usize = 16;

const COLORS: [Color; 5] = [Color::White, Color::Blue, Color::Black, Color::Red, Color::Green];
/// Mana values are counted up to here.
const VALUES: usize = 8;

/// Of the lands that chance would put into a hand, so many are still there: people play them, and keep their spells.
/// From `mtg-bot beliefs` with the decks for training.
const HELD: f32 = 0.6;

/// What a card can do to somebody's plans.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Class {
    /// Gets rid of a creature, or deals damage, at any time.
    FastRemoval,
    /// Changes a combat at any time.
    Trick,
    Counterspell,
    /// A creature that can come at any time.
    Ambush,
    SlowRemoval,
}
const CLASSES: usize = 5;

fn class(c: &Chars) -> Option<Class> {
    if c.is(CardType::Land) {
        return None;
    }
    let fast = c.is(CardType::Instant) || c.has(Keyword::Flash);
    if c.is(CardType::Creature) {
        return fast.then_some(Class::Ambush);
    }
    let d = does(c);
    let is = |tags: &[&str]| tags.iter().any(|t| d.get(t) > 0.0);
    if is(&["counters"]) {
        Some(Class::Counterspell)
    } else if is(&["destroys", "deals_damage", "fights", "moves"]) {
        Some(if fast { Class::FastRemoval } else { Class::SlowRemoval })
    } else if fast && is(&["boosts", "puts_counters"]) {
        Some(Class::Trick)
    } else {
        None
    }
}

/// How many questions there are about the opponent's hand.
pub const HIDDEN: usize = 6;

/// What the opponent really holds: a trick, a counterspell, fast removal, slow removal, a creature, a land. Only for learning to
/// guess it, from the true game: nothing that plays may look at this, and it is kept apart from what a network sees.
pub fn truly_holds(g: &Game, they: PlayerId) -> [f32; HIDDEN] {
    let mut out = [0.0; HIDDEN];
    for o in g.zone(Zone::Hand, they) {
        let c = g.chars(*o);
        let at = match class(c) {
            Some(Class::Trick) => 0,
            Some(Class::Counterspell) => 1,
            Some(Class::FastRemoval) => 2,
            Some(Class::SlowRemoval) => 3,
            _ if c.is(CardType::Creature) => 4,
            _ if c.is(CardType::Land) => 5,
            _ => continue,
        };
        out[at] = 1.0;
    }
    out
}

/// What is in the decks that people play: from the decks for training, never from those for exams.
#[derive(Serialize, Deserialize, Default)]
pub struct Prior {
    /// Of all cards.
    pub lands: f32,
    /// How many cards of a class and mana value a deck of 40 has of a color that it plays; at the end, without color.
    pub cards: [[[f32; VALUES]; CLASSES]; 6],
}
impl Prior {
    pub fn of(decks: &[mtg_engine::Deck]) -> Prior {
        let mut out = Prior::default();
        let (mut all, mut lands) = (0.0f32, 0.0f32);
        let mut playing = [0.0f32; 6];
        for d in decks {
            let size = d.main.len() as f32;
            let mut mine = [0; 6];
            let mut cards = [[[0.0f32; VALUES]; CLASSES]; 6];
            for card in &d.main {
                let c = Chars::printed(card);
                all += 1.0;
                if c.is(CardType::Land) {
                    lands += 1.0;
                    continue;
                }
                let identity = color_identity(card);
                let of: Vec<usize> = (0..5).filter(|i| identity.contains(COLORS[*i])).collect();
                let of = if of.is_empty() { vec![5] } else { of };
                for i in &of {
                    mine[*i] += 1;
                    if let Some(k) = class(&c) {
                        let v = (c.mana_value(0) as usize).min(VALUES - 1);
                        cards[*i][k as usize][v] += 40.0 / size / of.len() as f32;
                    }
                }
            }
            for i in 0..6 {
                // One or two cards of a color are a splash. Every deck could have cards without color.
                if mine[i] >= 3 || i == 5 {
                    playing[i] += 1.0;
                    for (to, from) in
                        out.cards[i].iter_mut().flatten().zip(cards[i].iter().flatten())
                    {
                        *to += from;
                    }
                }
            }
        }
        for (i, n) in playing.iter().enumerate() {
            out.cards[i].iter_mut().flatten().for_each(|x| *x /= n.max(1.0));
        }
        out.lands = lands / all.max(1.0);
        out
    }
}

static PRIOR: LazyLock<Prior> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/prior.json")).expect("it was written by `prior`")
});

/// What has to be known of each card of one's own deck.
#[derive(Clone, Copy)]
pub struct Sort {
    land: bool,
    creature: bool,
    value: u32,
    class: Option<Class>,
    damage: f32,
}
impl Sort {
    pub fn of(c: &Chars) -> Sort {
        Sort {
            land: c.is(CardType::Land),
            creature: c.is(CardType::Creature),
            value: c.mana_value(0),
            class: class(c),
            damage: if c.is(CardType::Creature) {
                0.0
            } else {
                does(c).get("damage_amount") as f32
            },
        }
    }
    fn removes(&self) -> bool {
        matches!(self.class, Some(Class::FastRemoval | Class::SlowRemoval))
    }
}

/// What the opponent did in earlier turns, as far as it says something about their hand.
#[derive(Default, Clone, Debug)]
pub struct Past {
    turn: u32,
    theirs: bool,
    open: f32,
    hand: f32,
    /// They ended their last turn with so much mana that they could have used, and how many turns were like that.
    held: f32,
    times: f32,
}
impl Past {
    pub fn see(&mut self, o: &Observation) {
        let them = PlayerId(1 - o.viewer.0);
        if o.turn != self.turn {
            if self.theirs {
                self.held = if self.hand > 0.0 { self.open } else { 0.0 };
                self.times += f32::from(self.held >= 2.0);
            }
            self.turn = o.turn;
        }
        self.theirs = o.active == them;
        self.open = open_lands(o, them).count() as f32;
        self.hand = o.players[them.index()].hand_size as f32;
    }
}

fn open_lands(o: &Observation, p: PlayerId) -> impl Iterator<Item = &ObjectView> {
    let mine = move |v: &&ObjectView| v.controller == Some(p) && v.chars.is(CardType::Land);
    o.battlefield.iter().filter(mine).filter(|v| !v.tapped)
}

/// A creature in a fight.
#[derive(Clone, Copy)]
struct Body {
    power: f32,
    left: f32,
    flying: bool,
    reach: bool,
    menace: bool,
    trample: bool,
    first: bool,
    deadly: bool,
    tough: bool,
}
impl Body {
    fn of(c: &Chars, damage: u32) -> Body {
        Body {
            power: c.power.unwrap_or(0).max(0) as f32,
            left: c.toughness.unwrap_or(0) as f32 - damage as f32,
            flying: c.has(Keyword::Flying),
            reach: c.has(Keyword::Reach),
            menace: c.has(Keyword::Menace),
            trample: c.has(Keyword::Trample),
            first: c.has(Keyword::FirstStrike) || c.has(Keyword::DoubleStrike),
            deadly: c.has(Keyword::Deathtouch),
            tough: c.has(Keyword::Indestructible),
        }
    }
    fn could_block(&self, a: &Body) -> bool {
        !a.flying || self.flying || self.reach
    }
    /// Whether this one alone would kill the other one, if nobody does anything.
    fn hits(&self, other: &Body) -> bool {
        !other.tough && self.power > 0.0 && (self.power >= other.left || self.deadly)
    }
    /// Which of the two die: this one, and the other one.
    fn fight(&self, other: &Body) -> [bool; 2] {
        let (a, b) = (self.hits(other), other.hits(self));
        [b && !(a && self.first && !other.first), a && !(b && other.first && !self.first)]
    }
}

/// How much gets through if the other side blocks what hurts most, each with one creature.
fn through(mut attackers: Vec<Body>, blockers: &[Body]) -> f32 {
    attackers.sort_by(|a, b| b.power.total_cmp(&a.power));
    let mut free = blockers.to_vec();
    // Those who can't stop a flier go first against the others.
    free.sort_by_key(|b| b.flying || b.reach);
    let mut out = 0.0;
    for a in &attackers {
        let able: Vec<usize> = (0..free.len()).filter(|i| free[*i].could_block(a)).collect();
        let needed = if a.menace { 2 } else { 1 };
        if able.len() < needed {
            out += a.power;
            continue;
        }
        let mut toughness = 0.0;
        for i in able[..needed].iter().rev() {
            toughness += free.remove(*i).left.max(0.0);
        }
        if a.trample {
            out += (a.power - toughness).max(0.0);
        }
    }
    out
}

/// At least one of so many, if `good` of `all` are, and `draws` are taken.
fn chance(good: f32, all: f32, draws: f32) -> f32 {
    if all <= 0.0 || draws <= 0.0 {
        return 0.0;
    }
    let mut none = 1.0;
    let mut left = draws.min(all);
    let mut i = 0.0;
    while left > 0.0 {
        // The last step may be a part of a draw.
        let miss = ((all - i - good) / (all - i)).clamp(0.0, 1.0);
        none *= miss.powf(left.min(1.0));
        left -= 1.0;
        i += 1.0;
    }
    1.0 - none
}

struct Sheet {
    values: Vec<f32>,
    names: Option<Vec<String>>,
}
impl Sheet {
    fn put(&mut self, name: &str, x: f32) {
        self.values.push(x);
        if let Some(n) = &mut self.names {
            n.push(name.to_string());
        }
    }
    fn is(&mut self, name: &str, x: bool) {
        self.put(name, f32::from(x));
    }
}

/// What is known when somebody is asked: the view, the own cards that are still to come, and the past.
pub struct Known<'a> {
    pub o: &'a Observation,
    /// The cards of the own library, and how many there are of each.
    pub library: Vec<(Sort, f32)>,
    pub past: &'a Past,
}

/// All of it by name, for people.
pub fn named(k: &Known) -> Vec<(String, f32)> {
    let mut s = Sheet { values: vec![], names: Some(vec![]) };
    work_out(k, &mut s);
    s.names.expect("it was asked for").into_iter().zip(s.values).collect()
}

pub fn about_game(k: &Known) -> Vec<f32> {
    let mut s = Sheet { values: Vec::with_capacity(THINK), names: None };
    work_out(k, &mut s);
    assert_eq!(s.values.len(), THINK, "the number of thoughts");
    s.values
}

fn work_out(k: &Known, s: &mut Sheet) {
    let o = k.o;
    let (me, them) = (o.viewer, PlayerId(1 - o.viewer.0));
    let [mine, theirs] = [me, them]
        .map(|p| o.battlefield.iter().filter(move |v| v.controller == Some(p)).collect::<Vec<_>>());
    let player = |p: PlayerId| &o.players[p.index()];
    let body = |v: &&ObjectView| Body::of(&v.chars, v.damage);
    let creature = |v: &&&ObjectView| v.chars.is(CardType::Creature);
    let creatures = |of: &[&ObjectView]| -> Vec<Body> {
        of.iter().filter(creature).filter(|v| !v.chars.has(Keyword::Defender)).map(body).collect()
    };
    let up = |of: &[&ObjectView]| -> Vec<Body> {
        of.iter().filter(creature).filter(|v| !v.tapped).map(body).collect()
    };
    let now = |of: &[&ObjectView]| -> Vec<Body> {
        let able = |v: &&&ObjectView| {
            !v.tapped
                && !v.chars.has(Keyword::Defender)
                && (!v.summoning_sick || v.chars.has(Keyword::Haste))
        };
        of.iter().filter(creature).filter(able).map(body).collect()
    };
    let all_of =
        |of: &[&ObjectView]| -> Vec<Body> { of.iter().filter(creature).map(body).collect() };
    let power = |v: &[Body]| v.iter().map(|b| b.power).sum::<f32>();
    let lands =
        |of: &[&ObjectView]| of.iter().filter(|v| v.chars.is(CardType::Land)).count() as f32;

    // Who is faster. A clock is the part of a life total that goes in one turn, so that 1 is the end.
    let mut clocks = [0.0; 2];
    for (n, (who, own, other)) in
        [("my", &mine, &theirs), ("their", &theirs, &mine)].into_iter().enumerate()
    {
        let target = player(if n == 0 { them } else { me }).life.max(1) as f32;
        let able = now(own);
        // Next turn, everything has untapped and nobody is sick.
        let (next, wall, open) = (creatures(own), all_of(other), up(other));
        let evasive: f32 =
            (next.iter()).filter(|a| !wall.iter().any(|b| b.could_block(a))).map(|a| a.power).sum();
        let sure = through(able.clone(), &open);
        s.put(&format!("{who} power that can attack now"), power(&able) / 10.0);
        s.put(&format!("{who} damage now through the best blocks"), sure / 10.0);
        s.is(&format!("{who} win now if nothing blocks"), power(&able) >= target);
        s.is(&format!("{who} win now through all blocks"), sure >= target);
        s.put(&format!("{who} clock without blocks"), (power(&next) / target).min(2.0));
        s.put(&format!("{who} clock with what can't be blocked"), (evasive / target).min(2.0));
        clocks[n] = through(next.clone(), &wall) / target;
        s.put(&format!("{who} clock through blocks"), clocks[n].min(2.0));
        s.put(&format!("{who} creatures"), all_of(own).len() as f32 / 4.0);
        let others = own.iter().filter(|v| !v.chars.is(CardType::Land)).count() as f32;
        let p = player(if n == 0 { me } else { them });
        s.put(&format!("{who} cards that count"), (others + p.hand_size as f32) / 8.0);
        s.put(&format!("{who} lands"), lands(own) / 5.0);
        let rounds = if o.round > 0 { o.round } else { o.turn.div_ceil(2) } as f32;
        s.put(&format!("{who} land drops missed"), (rounds - lands(own)).clamp(-4.0, 8.0) / 4.0);
        s.put(
            &format!("{who} turns until the library is empty"),
            1.0 / (1.0 + p.library_size as f32),
        );
    }
    s.put("ahead in the race", (clocks[0] - clocks[1]).clamp(-2.0, 2.0));
    let count =
        |of: &[&ObjectView]| of.iter().filter(|v| !v.chars.is(CardType::Land)).count() as f32;
    let hands = player(me).hand_size as f32 - player(them).hand_size as f32;
    s.put("cards ahead", (count(&mine) - count(&theirs) + hands) / 4.0);
    s.put("power ahead", (power(&all_of(&mine)) - power(&all_of(&theirs))) / 8.0);

    // How many have to stay at home.
    let mut home = all_of(&mine);
    home.sort_by_key(|b| !(b.flying || b.reach));
    let (life, coming) = (player(me).life as f32, creatures(&theirs));
    let enough = (0..=home.len()).find(|n| through(coming.clone(), &home[..*n]) < life);
    s.put("blockers needed at home", enough.unwrap_or(home.len()) as f32 / 4.0);
    s.is("lost next turn even with all at home", enough.is_none());
    let spare = home.len() as f32 - enough.unwrap_or(home.len()) as f32;
    s.put("creatures free to attack", spare / 4.0);

    // What is coming right now.
    let find = |id: ObjId| o.battlefield.iter().find(|v| v.id == id);
    let (mut unblocked, mut odd) = (0.0, 0.0);
    for a in o.combat.iter().filter(|a| a.defender == me) {
        let Some(v) = find(a.obj) else { continue };
        let b = body(&v);
        if a.blockers.is_empty() {
            unblocked += b.power;
        }
        // It runs into something that kills it for nothing. So either it is a mistake, or they have something.
        let bad = |x: &Body| x.could_block(&b) && b.fight(x) == [true, false];
        odd += f32::from(up(&mine).iter().any(bad));
    }
    s.put("life lost if nothing more blocks", (unblocked / life.max(1.0)).min(2.0));
    s.is("dead if nothing more blocks", unblocked >= life && unblocked > 0.0);
    s.put("attackers that run into a better blocker", odd / 2.0);

    // Mana, and what can be done with it.
    let open = open_lands(o, me).count() as f32 + player(me).mana.len() as f32;
    let hand: Vec<Sort> = player(me).hand.iter().map(|v| Sort::of(&v.chars)).collect();
    let spells: Vec<&Sort> = hand.iter().filter(|c| !c.land).collect();
    let can = |c: &&&Sort| c.value as f32 <= open;
    let mut sums = 1u64;
    for c in &spells {
        sums |= sums << c.value.min(63);
    }
    let used = (0..=(open as u32).min(62)).rev().find(|n| sums >> n & 1 == 1).unwrap_or(0) as f32;
    s.put("spells that can be paid for", spells.iter().filter(can).count() as f32 / 4.0);
    s.put("mana that could be used", used / 5.0);
    s.put("mana that would be left over", (open - used) / 5.0);
    s.put("lands in hand", hand.iter().filter(|c| c.land).count() as f32 / 3.0);
    let costly = spells.iter().filter(|c| c.value as f32 > lands(&mine)).count();
    s.put("spells that are too expensive", costly as f32 / 4.0);
    let holds = |k: Class| spells.iter().filter(can).any(|c| c.class == Some(k));
    s.is("can remove something at any time", holds(Class::FastRemoval));
    s.is("can change a combat", holds(Class::Trick));
    s.is("can counter a spell", holds(Class::Counterspell));
    let removal = spells.iter().filter(|c| c.removes()).count();
    s.put("removal in hand", removal as f32 / 2.0);
    let burn: f32 = spells.iter().filter(can).map(|c| c.damage).sum();
    let their_life = player(them).life.max(1) as f32;
    s.put("their life that spells could take", (burn / their_life).min(2.0));

    // What will be drawn: exact, because the own list is known.
    let all: f32 = k.library.iter().map(|c| c.1).sum();
    let of = |f: &dyn Fn(&Sort) -> bool| -> f32 {
        k.library.iter().filter(|c| f(&c.0)).map(|c| c.1).sum()
    };
    let next = lands(&mine) + 1.0;
    let land = of(&|c| c.land);
    s.put("draws a land", chance(land, all, 1.0));
    s.put("draws a land in two turns", chance(land, all, 2.0));
    s.put("draws a land in four turns", chance(land, all, 4.0));
    s.put("draws a creature", chance(of(&|c| c.creature), all, 1.0));
    s.put("draws removal", chance(of(&Sort::removes), all, 1.0));
    s.put("draws removal in three turns", chance(of(&Sort::removes), all, 3.0));
    let useful = of(&|c| !c.land && c.value as f32 <= next);
    s.put("draws a spell for next turn", chance(useful, all, 1.0));
    let last = of(&|c| c.damage >= their_life && c.damage > 0.0);
    s.put("draws the last damage", chance(last, all, 1.0));
    s.put("draws the last damage in three turns", chance(last, all, 3.0));
    let value: f32 = k.library.iter().filter(|c| !c.0.land).map(|c| c.0.value as f32 * c.1).sum();
    s.put("mana value of what is to come", value / (all - land).max(1.0) / 4.0);

    // What they may have. First, which colors they play.
    let seen: Vec<&ObjectView> = (o.battlefield.iter().chain(&o.stack).chain(&o.exile))
        .chain(&player(them).graveyard)
        .chain(&player(them).hand)
        .filter(|v| v.owner == them && !v.token && !v.face_down)
        .collect();
    let makes = |v: &ObjectView, c: Color| {
        let basic = v.chars.subtypes.iter().any(|t| t.basic_land_color() == Some(c));
        // What another land makes isn't worked out: it could be anything.
        basic || !v.chars.subtypes.iter().any(|t| t.basic_land_color().is_some())
    };
    let plays: Vec<bool> = (COLORS.iter())
        .map(|c| {
            seen.iter().any(|v| {
                let basic = v.chars.subtypes.iter().any(|t| t.basic_land_color() == Some(*c));
                basic || (!v.chars.is(CardType::Land) && v.chars.colors.contains(*c))
            })
        })
        .collect();
    let known = plays.iter().filter(|p| **p).count();
    let unseen = [0.4, 0.3, 0.1, 0.03, 0.03, 0.0][known];
    let colors: Vec<f32> = plays.iter().map(|p| if *p { 1.0 } else { unseen }).collect();
    let names = ["white", "blue", "black", "red", "green"];
    for (c, name) in colors.iter().zip(names) {
        s.put(&format!("they play {name}"), *c);
    }
    // Then, how many of what is still unknown is of a kind.
    let hidden =
        (player(them).hand_size - player(them).hand.len().min(player(them).hand_size)) as f32;
    let unknown = hidden + player(them).library_size as f32;
    let deck = unknown + seen.len() as f32;
    let shown: Vec<Sort> = seen.iter().map(|v| Sort::of(&v.chars)).collect();
    let shown_lands = shown.iter().filter(|c| c.land).count() as f32;
    let lands_left = (PRIOR.lands * deck - shown_lands).clamp(0.0, unknown);
    let share = HELD * lands_left / unknown.max(1.0);
    s.put("cards of theirs that nobody has seen", hidden / 4.0);
    s.put("lands among these", hidden * share / 4.0);
    s.put("spells among these", hidden * (1.0 - share) / 4.0);
    let their_open: Vec<&ObjectView> = open_lands(o, them).collect();
    let mana = their_open.len() as f32 + player(them).mana.len() as f32;
    let expected = |k: usize, mana: f32, only_open: bool| -> f32 {
        let most = (mana as usize).min(VALUES - 1);
        let mut n = 0.0;
        for (i, of) in PRIOR.cards.iter().enumerate() {
            let much = colors.get(i).copied().unwrap_or(1.0);
            // The colors that they have left open.
            let fits = i == 5 || !only_open || their_open.iter().any(|v| makes(v, COLORS[i]));
            if fits {
                n += much * of[k][..=most].iter().sum::<f32>();
            }
        }
        let used = shown
            .iter()
            .filter(|c| c.class.is_some_and(|x| x as usize == k) && c.value as f32 <= mana);
        (n * deck / 40.0 - used.count() as f32).max(0.0)
    };
    let kinds = ["fast removal", "a trick", "a counterspell", "an ambush", "slow removal"];
    let mut any = 0.0;
    for (k, name) in kinds.iter().enumerate() {
        let n = expected(k, mana, true);
        s.put(&format!("they can use {name} now"), chance(n, unknown, hidden));
        if k < 4 {
            any += n;
        }
    }
    s.put("they can answer now", chance(any, unknown, hidden));
    let theirs_next = lands(&theirs) + 1.0;
    for (k, name) in kinds.iter().enumerate() {
        let n = expected(k, theirs_next, false);
        // By then, they have drawn a card.
        s.put(&format!("they can use {name} next turn"), chance(n, unknown, hidden + 1.0));
    }
    s.put("mana they left unused last turn", k.past.held / 4.0);
    s.put("turns with mana left unused", k.past.times / 4.0);
}

/// For testing only: what was thought about the opponent's hand, and whether it is so. This looks at hidden cards.
pub fn truth(g: &Game, me: PlayerId, thoughts: &[(String, f32)]) -> Vec<(String, f32, bool)> {
    let them = PlayerId(1 - me.0);
    let o = g.observe(them);
    let hand: Vec<Sort> = o.players[them.index()].hand.iter().map(|v| Sort::of(&v.chars)).collect();
    let open = open_lands(&o, them).count() as u32;
    let kinds = [
        ("they can use fast removal now", Class::FastRemoval),
        ("they can use a trick now", Class::Trick),
        ("they can use a counterspell now", Class::Counterspell),
        ("they can use an ambush now", Class::Ambush),
    ];
    let has = |k: Class| hand.iter().any(|c| c.class == Some(k) && c.value <= open);
    let mut out = vec![];
    for (name, said) in thoughts {
        if let Some((_, k)) = kinds.iter().find(|k| k.0 == name) {
            out.push((name.clone(), *said, has(*k)));
        } else if name == "they can answer now" {
            out.push((name.clone(), *said, kinds.iter().any(|k| has(k.1))));
        } else if name == "lands among these" && !hand.is_empty() {
            // As the chance that one of them, whichever, is a land.
            let said = (said * 4.0 / hand.len() as f32).min(1.0);
            for c in &hand {
                out.push(("a card in their hand is a land".into(), said, c.land));
            }
        }
    }
    out
}

/// About one option, in quarters.
pub struct Weighing {
    /// Mana that is open, and what the instants in hand cost.
    open: u32,
    instants: Vec<(ObjId, u32)>,
    unblocked: f32,
    life: [f32; 2],
    /// What the spell that asks deals.
    damage: f32,
}
impl Weighing {
    pub fn new(g: &Game, o: &Observation, d: &Decision) -> Self {
        let (me, them) = (o.viewer.index(), 1 - o.viewer.index());
        let fast = |v: &&ObjectView| v.chars.is(CardType::Instant) || v.chars.has(Keyword::Flash);
        let power = |id: ObjId| g.chars(id).power.unwrap_or(0).max(0) as f32;
        let free = o.combat.iter().filter(|a| a.defender == o.viewer && a.blockers.is_empty());
        let asks = d.about.filter(|a| {
            // A spell on the stack or one's own card: whatever it is, both know it.
            o.stack.iter().chain(&o.players[me].hand).any(|v| v.id == *a && !v.face_down)
        });
        Weighing {
            open: (open_lands(o, o.viewer).count() + o.players[me].mana.len()) as u32,
            instants: (o.players[me].hand.iter().filter(fast))
                .map(|v| (v.id, v.chars.mana_value(0)))
                .collect(),
            unblocked: free.map(|a| power(a.obj)).sum(),
            life: [me, them].map(|i| o.players[i].life as f32),
            damage: asks.map_or(0.0, |a| does(g.chars(a)).get("damage_amount") as f32),
        }
    }

    pub fn of(&self, g: &Game, p: &Pick, viewer: PlayerId, taken: &[Pick]) -> [i8; WEIGH] {
        let mut out = [0i8; WEIGH];
        let mut put = |i: usize, x: f32| out[i] = (x * 4.0).clamp(-127.0, 127.0) as i8;
        let is = |b: bool| f32::from(b);
        let body = |id: ObjId| Body::of(g.chars(id), g.object(id).map_or(0, |o| o.damage));
        match p {
            Pick::Attack(a, to) => {
                let it = body(*a);
                let blocks = g.possible_blocks(&[*a], PlayerId(1 - viewer.0));
                let faced: Vec<Body> = blocks.iter().map(|b| body(b.0)).collect();
                let ends: Vec<_> = faced.iter().map(|b| it.fight(b)).collect();
                put(0, is(faced.is_empty()));
                put(1, faced.len() as f32 / 2.0);
                put(2, is(ends.contains(&[true, false])));
                put(3, is(ends.iter().any(|e| e[0])));
                put(4, is(!ends.is_empty() && ends.iter().all(|e| e[1])));
                let player = matches!(to, Entity::Player(_));
                put(5, if player { (it.power / self.life[1].max(1.0)).min(4.0) } else { 0.0 });
            }
            Pick::Block { blocker, attacker } => {
                let (it, other) = (body(*blocker), body(*attacker));
                let [dies, kills] = it.fight(&other);
                put(6, is(kills));
                put(7, is(dies));
                let helping =
                    |t: &&Pick| matches!(t, Pick::Block { attacker: a, .. } if a == attacker);
                let with: Vec<Body> = (taken.iter().filter(helping))
                    .filter_map(|t| match t {
                        Pick::Block { blocker, .. } => Some(body(*blocker)),
                        _ => None,
                    })
                    .collect();
                let together = it.power + with.iter().map(|b| b.power).sum::<f32>();
                put(8, is(together >= other.left && !other.tough));
                put(9, with.len() as f32);
                put(10, (other.power / self.life[0].max(1.0)).min(4.0));
                put(11, is(self.unblocked >= self.life[0]));
            }
            Pick::Choose(Choice::Cast(c) | Choice::CastAs { card: c, .. }) => {
                let value = g.chars(*c).mana_value(0);
                let left = self.open as f32 - value as f32;
                put(12, left / 2.0);
                let more = |i: &&(ObjId, u32)| i.0 != *c && i.1 as f32 <= left;
                put(13, is(self.instants.iter().any(|i| more(&i))));
            }
            Pick::Take(Entity::Object(t)) | Pick::Choose(Choice::Object(t))
                if self.damage > 0.0
                    && g.object(*t).is_some()
                    && g.chars(*t).is(CardType::Creature) =>
            {
                let left = body(*t).left;
                put(14, is(left <= self.damage));
                put(15, (self.damage - left) / 2.0);
            }
            Pick::Take(Entity::Player(p)) if self.damage > 0.0 && *p != viewer => {
                put(14, is(self.life[1] <= self.damage));
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(power: f32, left: f32) -> Body {
        let no = false;
        Body {
            power,
            left,
            flying: no,
            reach: no,
            menace: no,
            trample: no,
            first: no,
            deadly: no,
            tough: no,
        }
    }

    #[test]
    fn chances_are_those_of_drawing_without_putting_back() {
        // 17 of 40, one draw; and at least one of 2 in 3 draws of 10: 1 - 8/10 * 7/9 * 6/8.
        assert!((chance(17.0, 40.0, 1.0) - 0.425).abs() < 1e-6);
        assert!((chance(2.0, 10.0, 3.0) - (1.0 - 336.0 / 720.0)).abs() < 1e-6);
        assert_eq!(chance(0.0, 10.0, 3.0), 0.0);
        assert_eq!(chance(3.0, 3.0, 1.0), 1.0);
        assert_eq!(chance(3.0, 0.0, 1.0), 0.0);
        assert_eq!(chance(1.0, 5.0, 9.0), 1.0);
    }

    #[test]
    fn the_best_blocks_stop_what_hurts_most() {
        let (big, small) = (body(5.0, 5.0), body(2.0, 2.0));
        let flier = Body { flying: true, ..body(3.0, 1.0) };
        assert_eq!(through(vec![big, small], &[small]), 2.0);
        assert_eq!(through(vec![big, flier], &[small, small]), 3.0);
        let trampler = Body { trample: true, ..big };
        assert_eq!(through(vec![trampler], &[small]), 3.0);
        let menace = Body { menace: true, ..big };
        assert_eq!(through(vec![menace], &[small]), 5.0);
        assert_eq!(through(vec![menace], &[small, small]), 0.0);
    }

    #[test]
    fn fights_end_as_the_rules_say() {
        let (big, small) = (body(3.0, 3.0), body(2.0, 2.0));
        assert_eq!(small.fight(&big), [true, false]);
        assert_eq!(small.fight(&small), [true, true]);
        let first = Body { first: true, ..small };
        assert_eq!(first.fight(&small), [false, true]);
        let deadly = Body { deadly: true, ..body(1.0, 1.0) };
        assert_eq!(deadly.fight(&big), [true, true]);
    }
}
