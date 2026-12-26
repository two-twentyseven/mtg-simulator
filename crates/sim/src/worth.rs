//! What a position is worth to a player, as a rough estimate for agents that look ahead.
//!
//! All of this is about a game the agent has sampled, in which it may look at everything: what it
//! can't really know is a guess there.

use mtg_engine::{
    Game,
    card::{Ability, Keyword},
    state::{GameResult, PlayerSet, Zone},
    types::{CardType, Counters, Entity, ObjId, PlayerId},
    view::Chars,
};

/// What winning is worth. Nothing else comes close.
pub const WIN: f64 = 1e6;

/// A card in hand, except for lands.
const CARD: f64 = 1.6;

/// Those who win or lose with this player.
pub fn side(g: &Game, me: PlayerId) -> PlayerSet {
    let teams = &g.config().teams;
    let all = (0..g.players().len()).map(|i| PlayerId(i as u8));
    let same =
        |p: &PlayerId| *p == me || !teams.is_empty() && teams[p.index()] == teams[me.index()];
    all.filter(same).fold(PlayerSet::NONE, PlayerSet::and)
}

/// How good this position is for the player: what their side has, less what the others have.
pub fn worth(g: &Game, me: PlayerId) -> f64 {
    let mine = side(g, me);
    match g.result() {
        Some(GameResult::Win(p)) => return if mine.contains(*p) { WIN } else { -WIN },
        Some(GameResult::TeamWin(v)) => return if v.contains(&me) { WIN } else { -WIN },
        Some(_) => return 0.0,
        None => {}
    }
    let mut sum = 0.0;
    for (i, p) in g.players().iter().enumerate() {
        let who = PlayerId(i as u8);
        let sign = if mine.contains(who) { 1.0 } else { -1.0 };
        if p.lost.is_some() {
            // One opponent less is good, but doesn't win yet.
            sum += if who == me { -WIN } else { -40.0 * sign };
            continue;
        }
        let lands = p.hand.iter().filter(|o| g.chars(**o).is(CardType::Land)).count();
        let cards = (p.hand.len() - lands) as f64 * CARD + lands as f64 * 0.6;
        let poison = count(&p.counters, "poison");
        let running_out = 5usize.saturating_sub(p.library.len()) as f64;
        let commands = g.zone(Zone::Command, who).len() as f64;
        sum += sign * (life(p.life) + cards - poison - running_out + commands);
        sum += sign * permanents(g, who);
    }
    sum
}

fn count(counters: &Counters, kind: &str) -> f64 {
    counters.iter().find(|(k, _)| k.name() == kind).map_or(0.0, |(_, n)| f64::from(*n))
}
/// The last points matter more than the first.
fn life(n: i32) -> f64 {
    let n = f64::from(n.max(0));
    n.min(5.0)
        + (n - 5.0).clamp(0.0, 5.0) * 0.6
        + (n - 10.0).clamp(0.0, 10.0) * 0.35
        + (n - 20.0).max(0.0) * 0.15
}

fn permanents(g: &Game, p: PlayerId) -> f64 {
    let mut lands = 0;
    let mut sum = 0.0;
    for o in g.controlled_by(p) {
        let c = g.chars(o);
        if c.is(CardType::Land) && !c.is(CardType::Creature) {
            lands += 1;
            sum += if lands <= 7 { 2.0 } else { 0.7 };
        } else if !c.is_aura() {
            sum += permanent(g, o);
        }
    }
    // An Aura counts for whoever has what it's on, for better or worse.
    for &aura in g.battlefield().iter().filter(|o| g.chars(**o).is_aura()) {
        let on = match g.object(aura).and_then(|o| o.attached) {
            Some(Entity::Object(o)) => g.object(o).and_then(|o| o.controller),
            Some(Entity::Player(p)) => Some(p),
            None => None,
        };
        if on == Some(p) {
            let c = g.chars(aura);
            let value = 0.6 + 0.5 * f64::from(c.mana_value(0));
            sum += if hampers(c) { -1.5 * value } else { value };
        }
    }
    sum
}

/// Whether it is about what something can't do.
fn hampers(c: &Chars) -> bool {
    c.abilities.iter().any(|a| matches!(a, Ability::Cant { .. }))
}

/// What a permanent is worth to its controller.
pub fn permanent(g: &Game, o: ObjId) -> f64 {
    let (c, obj) = (g.chars(o), g.object(o).expect("it is there"));
    if c.is(CardType::Creature) {
        let ready = if obj.tapped { -0.2 } else { 0.0 };
        return creature(c) + ready;
    }
    let mana_value = f64::from(c.mana_value(0));
    if c.is(CardType::Planeswalker) {
        2.0 + count(&obj.counters, "loyalty")
    } else if c.is(CardType::Battle) {
        -0.3 * count(&obj.counters, "defense")
    } else {
        1.0 + 0.8 * mana_value
    }
}

/// What a creature like this is worth on the battlefield.
pub fn creature(c: &Chars) -> f64 {
    let (power, toughness) = (f64::from(c.power.unwrap_or(0)), f64::from(c.toughness.unwrap_or(0)));
    let mut sum = 0.8 + 0.9 * power.max(0.0) + 0.6 * toughness.max(0.0);
    for (k, each) in [
        (Keyword::Flying, 0.35),
        (Keyword::DoubleStrike, 0.7),
        (Keyword::Lifelink, 0.3),
        (Keyword::Trample, 0.15),
        (Keyword::Menace, 0.15),
        (Keyword::FirstStrike, 0.2),
        (Keyword::Vigilance, 0.15),
        (Keyword::Defender, -0.6),
    ] {
        if c.has(k) {
            sum += each * power.max(0.0);
        }
    }
    for (k, once) in [
        (Keyword::Deathtouch, 1.5),
        (Keyword::Hexproof, 0.8),
        (Keyword::Indestructible, 2.0),
        (Keyword::Reach, 0.3),
    ] {
        if c.has(k) {
            sum += once;
        }
    }
    // Whatever else it does.
    let does = |a: &&Ability| {
        matches!(a, Ability::Activated(_) | Ability::Triggered(_) | Ability::Static(_))
    };
    sum + 0.4 * c.abilities.iter().filter(does).count() as f64
}

/// How much a player would like to have this card in hand, given that many lands on the
/// battlefield and in hand.
pub fn card(c: &Chars, lands: usize) -> f64 {
    let mana_value = f64::from(c.mana_value(0));
    if c.is(CardType::Land) {
        return if lands < 4 {
            5.0
        } else if lands < 6 {
            2.0
        } else {
            0.5
        };
    }
    let body = if c.is(CardType::Creature) { creature(c) } else { 1.6 + 0.8 * mana_value };
    // What can't be cast for many turns isn't worth much yet.
    body - (mana_value - lands as f64 - 1.0).max(0.0)
}
