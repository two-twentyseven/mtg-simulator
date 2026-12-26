//! Rules of thumb: answers that need no looking ahead. They decide about mulligans, paying,
//! attacking, and blocking for the agents that do look ahead, and everything while those imagine
//! how a game goes on.
//!
//! Like `worth`, this is about games that an agent has sampled.

use crate::{
    agent::random_answer,
    worth::{self, card, permanent, side},
};
use mtg_engine::{
    Game,
    card::Keyword,
    decision::{Answer, Choice, Decision, Kind, Next, Pick, Reason},
    rng::Rng,
    state::{Step, Zone},
    types::{CardType, Entity, ObjId, PlayerId},
};

/// How many targets of others it looks at.
const AIMS: usize = 4;

/// What to do with priority.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pace {
    /// Pass, always.
    Pass,
    /// Pass too, but try out whom to target.
    Aim,
    /// Play lands and cast anything, preferring what costs more.
    Play,
}

/// What a player has already tried in this step. Attacks and spells are taken back if their costs
/// can't be paid after all, and whoever then does the same again never gets anywhere.
#[derive(Default)]
pub struct Memory {
    when: Option<(u32, Step)>,
    declared: Vec<Answer>,
    begun: Vec<Choice>,
}
impl Memory {
    /// Forget what was before this step.
    pub fn now(&mut self, g: &Game) {
        let now = Some((g.turn().number, g.turn().step));
        if self.when != now {
            *self = Memory { when: now, ..Memory::default() };
        }
    }
    pub fn note(&mut self, d: &Decision, a: &Answer) {
        match (&d.kind, a) {
            (Kind::Attack(_) | Kind::Block(_), a) => self.declared.push(a.clone()),
            (Kind::Choose { options, .. }, Answer::Choose(i)) if d.reason == Reason::Priority => {
                self.begun.push(options[*i]);
            }
            _ => {}
        }
    }
    /// Whether attackers or blockers have been declared more than once.
    pub fn is_repeating(&self) -> bool {
        self.declared.len() > 1
    }
    /// The last answer that was noted, to a question like this one, wasn't given after all.
    pub fn forget_last(&mut self, d: &Decision) {
        match d.kind {
            Kind::Attack(_) | Kind::Block(_) => drop(self.declared.pop()),
            _ if d.reason == Reason::Priority => drop(self.begun.pop()),
            _ => {}
        }
    }
    /// Whether this was begun and didn't work: once cast, a card would be another object.
    pub fn has_failed(&self, c: &Choice) -> bool {
        matches!(c, Choice::Cast(_) | Choice::CastAs { .. }) && self.begun.contains(c)
    }
    /// If attackers or blockers have been declared in vain: as few as possible, and after that anything.
    pub fn instead(&mut self, d: &Decision, rng: &mut Rng) -> Option<Answer> {
        if self.declared.is_empty() || !matches!(d.kind, Kind::Attack(_) | Kind::Block(_)) {
            return None;
        }
        let few = |p: &Pick, _: &[Pick]| match p {
            Pick::Attack(..) | Pick::Block { .. } => -1.0,
            _ => 0.0,
        };
        let least = pick(d, few);
        let again = self.declared.contains(&least);
        let answer = if again { random_answer(d, rng) } else { least };
        self.declared.push(answer.clone());
        Some(answer)
    }
}

/// An answer to the pending decision of this sampled game.
pub fn answer(g: &Game, pace: Pace, rng: &mut Rng) -> Answer {
    let d = g.decision().expect("a decision is pending");
    if let Next::Done(only) = d.next(&[]) {
        return only;
    }
    match (d.reason, &d.kind) {
        (Reason::StartingPlayer, _) => {
            pick(d, |p, _| (*p == Pick::Choose(Choice::Player(d.decider))) as u8 as f64)
        }
        (Reason::Mulligan, _) => Answer::YesNo(!is_keepable(g, d.player)),
        (Reason::Priority, Kind::Choose { options, .. }) => Answer::Choose(match pace {
            Pace::Pass | Pace::Aim => pass(options),
            Pace::Play => play(g, options, rng).unwrap_or(pass(options)),
        }),
        (Reason::ManaAbilities, Kind::Choose { options, reverses }) => {
            let advice = g.payment_advice().and_then(|a| options.iter().position(|o| *o == a));
            match advice.filter(|i| Some(*i) != *reverses) {
                Some(i) => Answer::Choose(i),
                None => random_answer(d, rng),
            }
        }
        (Reason::Targets, Kind::Select { from, min, max, .. }) if pace != Pace::Pass => {
            aim(g, d, from, *min, *max, rng)
        }
        (Reason::ManaColor, _) => mana_color(g, d, rng),
        (Reason::SpendMana, _) => Answer::Choose(0),
        (_, Kind::Attack(_)) => attack(g, d),
        (_, Kind::Block(_)) => block(g, d),
        (_, Kind::Divide { .. }) => divide(g, d),
        (Reason::MulliganBottom, Kind::Select { from, min, .. }) => {
            mulligan_bottom(g, d.player, from, *min)
        }
        (_, Kind::Select { from, min, max, ordered: false }) => select(g, d, from, *min, *max),
        (Reason::May | Reason::MayPay, _) => Answer::YesNo(true),
        _ => random_answer(d, rng),
    }
}

/// Build the answer whose steps score best, one after the other. A step also gets the picks
/// before it. The first one of several with the same score is taken.
pub fn pick(d: &Decision, mut score: impl FnMut(&Pick, &[Pick]) -> f64) -> Answer {
    let (mut picks, mut taken) = (vec![], vec![]);
    loop {
        match d.next(&picks) {
            Next::Done(a) => return a,
            Next::Pick(options) => {
                let mut best = (0, f64::NEG_INFINITY);
                for (i, o) in options.iter().enumerate() {
                    let s = score(o, &taken);
                    if s > best.1 {
                        best = (i, s);
                    }
                }
                picks.push(best.0);
                taken.push(options[best.0]);
            }
        }
    }
}

fn pass(options: &[Choice]) -> usize {
    options.iter().position(|o| *o == Choice::Pass).unwrap_or(0)
}

/// Six or seven cards of which two to five are lands, and any smaller hand.
fn is_keepable(g: &Game, p: PlayerId) -> bool {
    let hand = &g.player(p).hand;
    let lands = hand.iter().filter(|o| g.chars(**o).is(CardType::Land)).count();
    hand.len() < 6 || (2..=5).contains(&lands)
}

/// A land if there is one, or else a spell, more likely one that costs more.
fn play(g: &Game, options: &[Choice], rng: &mut Rng) -> Option<usize> {
    let land = |o: &Choice| matches!(o, Choice::PlayLand(_) | Choice::PlayBack(_));
    if let Some(i) = options.iter().position(land) {
        return Some(i);
    }
    // Most of the time goes to looking at spells, so it is done only when most of them are cast.
    let me = g.decision().expect("it is asked for").decider;
    if !g.stack().is_empty() || !g.turn().step.is_main() || !g.is_active(me) {
        return None;
    }
    let mut weights = vec![];
    for (i, o) in options.iter().enumerate() {
        let (Choice::Cast(card) | Choice::CastAs { card, .. }) = o else { continue };
        weights.push((i, 1 + g.chars(*card).mana_value(0) as usize));
    }
    let all: usize = weights.iter().map(|w| w.1).sum();
    if all == 0 {
        return None;
    }
    let mut at = rng.below(all);
    let chosen = weights.into_iter().find(|w| {
        let here = at < w.1;
        at = at.saturating_sub(w.1);
        here
    });
    let i = chosen?.0;
    // It can be that there are only bad targets.
    let (Choice::Cast(card) | Choice::CastAs { card, .. }) = options[i] else { return None };
    if g.chars(card).spells().iter().any(|b| b.requires_target())
        && outcome(g, me, Answer::Choose(i), Pace::Aim, rng) <= worth::worth(g, me)
    {
        return None;
    }
    Some(i)
}

/// What a position is worth in which this answer was given and what is on the stack has resolved.
fn outcome(g: &Game, me: PlayerId, first: Answer, pace: Pace, rng: &mut Rng) -> f64 {
    let mut then = g.clone();
    let mut next = Some(first);
    let step = |g: &Game| (g.turn().number, g.turn().step);
    for _ in 0..40 {
        let Some(d) = then.decision() else { break };
        // If nobody can do anything, the game goes on by itself, and what lasts for a turn ends.
        let quiet =
            then.stack().is_empty() && (d.reason == Reason::Priority || step(&then) != step(g));
        let a = match next.take() {
            Some(a) => a,
            None if quiet => break,
            None => answer(&then, pace, rng),
        };
        if then.submit(a).is_err() {
            break;
        }
        then.run();
    }
    worth::worth(&then, me)
}

/// Some of what the player likes least, or what they like most: whatever turns out best.
fn aim(g: &Game, d: &Decision, from: &[Entity], min: usize, max: usize, rng: &mut Rng) -> Answer {
    let mut all: Vec<_> = from.iter().map(|e| (likes(g, d.decider, *e), *e)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bad = all.iter().filter(|x| x.0 < 0.0).count();
    let mut tries = vec![];
    if max == 1 {
        tries.extend(all.iter().take(bad.min(AIMS)).map(|x| vec![x.1]));
        tries.extend(all.last().filter(|x| x.0 >= 0.0).map(|x| vec![x.1]));
    } else {
        tries.push(all.iter().take(bad.clamp(min, max)).map(|x| x.1).collect());
        let good = (all.len() - bad).clamp(min, max);
        tries.push(all.iter().rev().take(good).map(|x| x.1).collect());
        tries.dedup();
    }
    let mut best = (f64::NEG_INFINITY, Answer::Select(vec![]));
    let only = tries.len() == 1;
    for a in tries.into_iter().map(Answer::Select) {
        if only {
            return a;
        }
        let value = outcome(g, d.decider, a.clone(), Pace::Pass, rng);
        if value > best.0 {
            best = (value, a);
        }
    }
    best.1
}

/// One with which what is being paid for can still be paid.
fn mana_color(g: &Game, d: &Decision, rng: &mut Rng) -> Answer {
    let Kind::Choose { options, .. } = &d.kind else { return random_answer(d, rng) };
    let works = |i: &usize| {
        let mut then = g.clone();
        then.submit(Answer::Choose(*i)).is_ok() && {
            then.run();
            then.payment_in_sight()
        }
    };
    let found = (0..options.len()).find(works);
    found.map_or_else(|| random_answer(d, rng), Answer::Choose)
}

/// How much this player likes that something is there: negative for what others have.
pub fn likes(g: &Game, me: PlayerId, e: Entity) -> f64 {
    let mine = side(g, me);
    match e {
        Entity::Player(p) => {
            if mine.contains(p) {
                5.0
            } else {
                -5.0
            }
        }
        Entity::Object(o) => {
            let Some(obj) = g.object(o) else { return 0.0 };
            let of = obj.controller.unwrap_or(obj.owner);
            let value = if obj.zone == Zone::Battlefield {
                permanent(g, o)
            } else {
                card(g.chars(o), lands(g, obj.owner))
            };
            if mine.contains(of) { value } else { -value }
        }
    }
}
/// On the battlefield and in the hand.
fn lands(g: &Game, p: PlayerId) -> usize {
    let hand = g.player(p).hand.iter().copied();
    g.controlled_by(p).chain(hand).filter(|o| g.chars(*o).is(CardType::Land)).count()
}

/// Whether it is about losing what is chosen, or about getting it.
fn loses(r: Reason) -> Option<bool> {
    match r {
        Reason::HandSize | Reason::Discard | Reason::Sacrifice | Reason::PayCost => Some(true),
        Reason::Search
        | Reason::Untap
        | Reason::LegendRule
        | Reason::Companion
        | Reason::Conspiracies
        | Reason::CommandZone => Some(false),
        _ => None,
    }
}
fn select(g: &Game, d: &Decision, from: &[Entity], min: usize, max: usize) -> Answer {
    let loses = loses(d.reason).unwrap_or(true);
    let mut all: Vec<_> = from.iter().map(|e| (likes(g, d.decider, *e), *e)).collect();
    // What one likes least goes first.
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !loses {
        all.reverse();
    }
    let n = if loses { min } else { all.iter().filter(|x| x.0 > 0.0).count().clamp(min, max) };
    Answer::Select(all.into_iter().take(n).map(|x| x.1).collect())
}
/// Keep about as many lands as other cards.
fn mulligan_bottom(g: &Game, p: PlayerId, from: &[Entity], n: usize) -> Answer {
    let mut hand: Vec<_> = from.iter().filter_map(|e| e.object()).collect();
    let mut out = vec![];
    for _ in 0..n {
        let lands = hand.iter().filter(|o| g.chars(**o).is(CardType::Land)).count();
        let too_many = lands * 2 > hand.len();
        let bad = |o: &ObjId| {
            let c = g.chars(*o);
            let is_land = c.is(CardType::Land);
            (is_land == too_many, c.mana_value(0))
        };
        let i = (0..hand.len()).max_by_key(|i| bad(&hand[*i])).expect("there are enough cards");
        out.push(hand.remove(i).into());
    }
    debug_assert!(out.len() == n && g.player(p).hand.len() >= n);
    Answer::Select(out)
}

// ---- Combat ----

/// What matters about a creature in combat.
#[derive(Clone, Copy)]
struct Fighter {
    id: ObjId,
    power: i32,
    /// Damage that would destroy it.
    left: i32,
    worth: f64,
    deathtouch: bool,
    first: bool,
    indestructible: bool,
}
impl Fighter {
    fn new(g: &Game, id: ObjId) -> Self {
        let (c, o) = (g.chars(id), g.object(id).expect("it is there"));
        let twice = c.has(Keyword::DoubleStrike);
        Fighter {
            id,
            power: c.power.unwrap_or(0).max(0) * if twice { 2 } else { 1 },
            left: c.toughness.unwrap_or(0) - o.damage as i32,
            worth: worth::creature(c),
            deathtouch: c.has(Keyword::Deathtouch),
            first: twice || c.has(Keyword::FirstStrike),
            indestructible: c.has(Keyword::Indestructible),
        }
    }
    /// Whether it would, if nothing stopped it from dealing its damage.
    fn could_kill(&self, other: &Fighter) -> bool {
        !other.indestructible && (self.power >= other.left || self.deathtouch && self.power > 0)
    }
    /// Whether it destroys the other one if the two fight.
    fn kills(&self, other: &Fighter) -> bool {
        self.could_kill(other) && !(other.first && !self.first && other.could_kill(self))
    }
}

/// Attack with what is safe, with what trades well, and with everything if that wins.
fn attack(g: &Game, d: &Decision) -> Answer {
    let Kind::Attack(pairs) = &d.kind else { unreachable!("it is an attack") };
    let mut mine: Vec<Fighter> = vec![];
    let mut whom: Vec<PlayerId> = vec![];
    for (a, e) in &pairs.pairs {
        if !mine.iter().any(|f| f.id == *a) {
            mine.push(Fighter::new(g, *a));
        }
        whom.extend(e.player().filter(|p| !whom.contains(p)));
    }
    // The weakest opponent.
    let victim = whom.into_iter().min_by_key(|p| (g.player(*p).life, p.0));
    let Some(victim) = victim else {
        return pick(d, |p, _| matches!(p, Pick::Attack(..)) as u8 as f64);
    };
    mine.sort_by_key(|f| -f.power);
    let ids: Vec<_> = mine.iter().map(|f| f.id).collect();
    let blocks = g.possible_blocks(&ids, victim);
    let blockers =
        |a: ObjId| blocks.iter().filter(move |x| x.1 == a.into()).map(|x| Fighter::new(g, x.0));
    let life = g.player(victim).life;
    let mut all: Vec<_> = blocks.iter().map(|x| x.0).collect();
    all.sort();
    all.dedup();
    let (free, blocked): (Vec<_>, Vec<_>) =
        mine.iter().partition(|f| blockers(f.id).next().is_none());
    let through = |v: &[&Fighter]| v.iter().map(|f| f.power).sum::<i32>();
    let sure = through(&free) + through(blocked.get(all.len()..).unwrap_or(&[]));
    let mut chosen: Vec<Fighter> = vec![];
    if sure >= life {
        chosen.clone_from(&mine);
    } else {
        for f in mine.iter().filter(|f| f.power > 0) {
            // Whoever could stop it has to lose about as much.
            let good = |b: Fighter| !b.kills(f) || f.kills(&b) && b.worth >= 0.9 * f.worth;
            if blockers(f.id).all(good) {
                chosen.push(*f);
            }
        }
        hold_back(g, d.decider, &mut chosen);
    }
    let goes = |a: ObjId| chosen.iter().any(|f| f.id == a);
    // Planeswalkers first, as long as that doesn't take what would win.
    let mut open: Vec<(ObjId, i32)> = vec![];
    for (_, e) in &pairs.pairs {
        let Some(o) = e.object().filter(|_| sure < life) else { continue };
        let object = g.object(o).expect("it can be attacked");
        let left =
            object.counters.iter().find(|(k, _)| k.name() == "loyalty" || k.name() == "defense");
        if !open.iter().any(|x| x.0 == o) {
            open.push((o, left.map_or(0, |(_, n)| *n as i32)));
        }
    }
    pick(d, |p, taken| match p {
        Pick::Attack(a, e) if goes(*a) => match e {
            Entity::Player(p) => {
                if *p == victim {
                    2.0
                } else {
                    1.0
                }
            }
            Entity::Object(o) => {
                let sent = taken.iter().filter_map(|t| match t {
                    Pick::Attack(a, to) if *to == Entity::Object(*o) => {
                        Some(Fighter::new(g, *a).power)
                    }
                    _ => None,
                });
                let left = open.iter().find(|x| x.0 == *o).map_or(0, |x| x.1);
                if sent.sum::<i32>() < left { 3.0 } else { 0.0 }
            }
        },
        Pick::Attack(..) => -1.0,
        _ => 0.5,
    })
}

/// Leave enough at home not to lose to what the others have now.
fn hold_back(g: &Game, me: PlayerId, chosen: &mut Vec<Fighter>) {
    let mine = side(g, me);
    let creature = |o: &ObjId| g.chars(*o).is(CardType::Creature);
    let mut theirs: Vec<i32> = vec![];
    for p in g.players_from(me).filter(|p| !mine.contains(*p)) {
        theirs.extend(g.controlled_by(p).filter(creature).map(|o| Fighter::new(g, o).power));
    }
    theirs.sort_by_key(|p| -p);
    let at_home = |chosen: &[Fighter]| {
        let stays = |o: &ObjId| {
            let goes = chosen.iter().any(|f| f.id == *o) && !g.chars(*o).has(Keyword::Vigilance);
            creature(o) && !goes
        };
        g.controlled_by(me).filter(stays).count()
    };
    let life = g.player(me).life;
    while !chosen.is_empty() {
        let hurt: i32 = theirs.iter().skip(at_home(chosen)).sum();
        if hurt < life {
            return;
        }
        chosen.pop(); // The weakest one.
    }
}

/// Block where that is worth it, and to stay alive wherever that is possible.
fn block(g: &Game, d: &Decision) -> Answer {
    let Kind::Block(pairs) = &d.kind else { unreachable!("it is a block") };
    let me = d.decider;
    let mine = side(g, me);
    let attackers = g.turn().attackers.iter();
    let to_me = |a: &&mtg_engine::state::Attacker| {
        a.target.is_some_and(|t| t.player().is_some_and(|p| mine.contains(p)))
    };
    let mut coming: Vec<Fighter> =
        attackers.clone().filter(to_me).map(|a| Fighter::new(g, a.obj)).collect();
    let others = attackers.filter(|a| !to_me(a) && mine.contains(a.defender));
    let mut all = coming.clone();
    all.extend(others.map(|a| Fighter::new(g, a.obj)));
    all.sort_by_key(|f| -f.power);
    coming.sort_by_key(|f| -f.power);
    let mut plan: Vec<(ObjId, ObjId)> = vec![];
    let able = |a: ObjId, plan: &[(ObjId, ObjId)]| -> Vec<Fighter> {
        let free = |x: &&(ObjId, Entity)| x.1 == a.into() && !plan.iter().any(|p| p.0 == x.0);
        pairs.pairs.iter().filter(free).map(|x| Fighter::new(g, x.0)).collect()
    };
    for a in &all {
        let gain = |b: &Fighter| {
            let won = if b.kills(a) { a.worth } else { 0.0 };
            let lost = if a.kills(b) { b.worth } else { 0.0 };
            won - lost + if lost == 0.0 { 0.3 } else { 0.0 }
        };
        let best = able(a.id, &plan).into_iter().max_by(|x, y| gain(x).total_cmp(&gain(y)));
        if let Some(b) = best.filter(|b| gain(b) >= -0.1) {
            plan.push((b.id, a.id));
        }
    }
    let life = g.player(me).life;
    for a in &coming {
        let open = |f: &&Fighter| !plan.iter().any(|p| p.1 == f.id);
        if coming.iter().filter(open).map(|f| f.power).sum::<i32>() < life {
            break;
        }
        if plan.iter().any(|p| p.1 == a.id) {
            continue;
        }
        let least = able(a.id, &plan).into_iter().min_by(|x, y| x.worth.total_cmp(&y.worth));
        plan.extend(least.map(|b| (b.id, a.id)));
    }
    pick(d, |p, _| match p {
        Pick::Block { blocker, attacker } => {
            if plan.contains(&(*blocker, *attacker)) {
                1.0
            } else {
                -1.0
            }
        }
        _ => 0.0,
    })
}

/// Destroy as much as possible, what is worth most first. The rest goes to the last one, which is
/// whom a creature with trample attacks.
fn divide(g: &Game, d: &Decision) -> Answer {
    let Kind::Divide { total, among, .. } = &d.kind else { unreachable!("it is divided") };
    let mine = side(g, d.decider);
    let enough: Vec<u32> = among
        .iter()
        .map(|e| {
            let Entity::Object(o) = e else { return 0 };
            let Some(obj) = g.object(*o).filter(|o| o.zone == Zone::Battlefield) else { return 0 };
            if obj.controller.is_some_and(|p| mine.contains(p)) {
                return 0;
            }
            let f = Fighter::new(g, *o);
            f.left.max(0) as u32
        })
        .collect();
    let mut left = *total;
    let mut order: Vec<usize> = (0..among.len()).collect();
    order.sort_by(|a, b| likes(g, d.decider, among[*a]).total_cmp(&likes(g, d.decider, among[*b])));
    let mut plan = vec![0; among.len()];
    for i in order {
        if enough[i] > 0 && enough[i] <= left {
            plan[i] = enough[i];
            left -= enough[i];
        }
    }
    if let Some(last) = plan.last_mut() {
        *last += left;
    }
    pick(d, |p, _| {
        let Pick::Assign(e, n) = p else { return 0.0 };
        let i = among.iter().position(|x| x == e).expect("it is one of them");
        -f64::from(n.abs_diff(plan[i]))
    })
}
