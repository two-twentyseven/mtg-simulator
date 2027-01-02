//! What the network sees of a decision: only what the player may know, and nothing that is an opinion.
//!
//! There are three parts: numbers about the game, a row for each object, and a row for each option. The order of
//! objects means nothing. Numbers in rows are kept in quarters, so that a few bytes are enough to learn from later.

use crate::{
    cards::Book,
    memory::{MEMORY, remembered},
    think::{HIDDEN, Known, Past, Sort, THINK, WEIGH, Weighing, about_game, named, truly_holds},
};
use mtg_engine::{
    Game,
    decision::{Choice, Decision, Form, Pick, Reason},
    keywords::Keyword,
    observe::{ObjectView, Observation},
    state::Step,
    types::{CardType, Entity, ObjId, PlayerId},
    view::Chars,
};
use std::{collections::HashMap, sync::Arc};

/// How many numbers there are about the game: the plain ones, then one for each reason to be asked, and what a player
/// works out from them (`think.rs`). Networks without the part `facts` see only what comes before that.
pub const GLOBALS: usize = MEMORY_GLOBALS + HIDDEN;
/// Without what the opponent really holds, which only networks with the part `peek` see. These cheat, to measure what it is worth.
pub const MEMORY_GLOBALS: usize = FACTUAL_GLOBALS + MEMORY;
/// Without what it remembers of the opponent (`memory.rs`), which only networks with the part `memory` see.
pub const FACTUAL_GLOBALS: usize = SIMPLE_GLOBALS + THINK;
pub const SIMPLE_GLOBALS: usize = PLAIN + REASONS;
const PLAIN: usize = 64;
const REASONS: usize = 104;
// The last one there is.
const _: () = assert!((Reason::PartsOrder as usize) < REASONS);
/// How many there are for an object.
pub const OBJECT: usize = 48;
/// How many there are for an option, again with what is worked out at the end.
pub const OPTION: usize = SIMPLE_OPTION + WEIGH;
pub const SIMPLE_OPTION: usize = 72;
/// Where objects are.
pub const GROUPS: usize = 10;
/// One in a row.
const YES: i8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Group {
    MyBoard,
    TheirBoard,
    MyHand,
    /// What is known of it.
    TheirHand,
    MyGraveyard,
    TheirGraveyard,
    Stack,
    Exile,
    /// What must still be in the library, with how many there are of each: known from the deck list.
    MyLibrary,
    /// Cards whose place in a library is known, and everything else.
    Other,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    /// In the book of cards.
    pub card: u32,
    pub group: u8,
    /// How many there are of it.
    pub count: u8,
    pub about: [i8; OBJECT],
}

#[derive(Clone, PartialEq, Debug)]
pub struct Choosable {
    pub about: [i8; OPTION],
    /// Which objects it is about: the one that does something, and the one it is done to.
    pub objects: [Option<u32>; 2],
}

impl Choosable {
    /// Which of the first abilities of its card this uses, if that is what it does.
    pub fn ability(&self) -> Option<usize> {
        const ACTIVATE: usize = 15;
        (self.about[ACTIVATE] != 0).then(|| (46..52).position(|i| self.about[i] != 0).unwrap_or(0))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Input {
    pub globals: Vec<f32>,
    pub objects: Vec<Row>,
    pub options: Vec<Choosable>,
    /// The objects picked so far for the same answer.
    pub taken: Vec<u32>,
    /// What has to do with what.
    pub links: Vec<Link>,
    /// How many of them don't come from the picks for this answer.
    pub lasting: usize,
}

/// What `Encoder::options` needs from the state.
pub struct Places {
    /// Which row each object has.
    pub rows: HashMap<ObjId, u32>,
    weighing: Weighing,
}

/// How two objects belong together. The first one does it to the second one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Bond {
    Blocks,
    AttachedTo,
    Targets,
    ComesFrom,
    /// Picked for the answer that isn't complete yet.
    WillBlock,
    WillAttack,
}

/// How many kinds there are.
pub const BONDS: usize = 6;
const _: () = assert!(Bond::WillAttack as usize + 1 == BONDS);

/// Rows of objects. After the last one come the viewer and the opponent.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Link {
    pub bond: Bond,
    pub from: u32,
    pub to: u32,
}

fn links(o: &Observation, places: &HashMap<ObjId, u32>, rows: usize) -> Vec<Link> {
    let place = |e: Entity| match e {
        Entity::Object(o) => places.get(&o).copied(),
        Entity::Player(p) => Some(rows as u32 + u32::from(p != o.viewer)),
    };
    let mut out = vec![];
    let mut add = |bond, from: ObjId, to: Entity| {
        if let (Some(from), Some(to)) = (place(from.into()), place(to)) {
            out.push(Link { bond, from, to });
        }
    };
    for a in &o.combat {
        a.blockers.iter().for_each(|b| add(Bond::Blocks, *b, a.obj.into()));
    }
    for v in &o.battlefield {
        v.attached.into_iter().for_each(|to| add(Bond::AttachedTo, v.id, to));
    }
    for v in &o.stack {
        let Some(a) = &v.announced else { continue };
        a.targets.iter().flatten().for_each(|to| add(Bond::Targets, v.id, *to));
        a.source.into_iter().for_each(|to| add(Bond::ComesFrom, v.id, to.into()));
    }
    out
}

/// Turns what one player sees into numbers, through a whole game.
#[derive(Clone)]
pub struct Encoder<'a> {
    book: &'a Book,
    /// The rows of the cards by name, so that the book is asked only once.
    found: HashMap<Arc<str>, u32>,
    /// The player's own deck.
    deck: Vec<(Arc<str>, u32, u8)>,
    /// What kind of card each of these is.
    sorts: Vec<Sort>,
    past: Past,
    /// What this player has begun in this step. Actions that turn out to be impossible are taken back, so that without
    /// this, one could try the same thing forever and not know it.
    begun: Vec<Choice>,
    when: Option<(u32, Step)>,
    /// Whether to look at what the opponent did. For all others this is 0, which costs nothing.
    remembers: bool,
    /// Whether it cheats, and sees what the opponent holds.
    peeks: bool,
}

fn small(n: i64) -> i8 {
    n.clamp(-127, 127) as i8
}

impl<'a> Encoder<'a> {
    pub fn new(book: &'a Book, deck: &mtg_engine::Deck) -> Self {
        let mut mine: Vec<(Arc<str>, u32, u8)> = vec![];
        for card in &deck.main {
            match mine.iter_mut().find(|c| c.0 == card.name) {
                Some(c) => c.2 = c.2.saturating_add(1),
                None => {
                    let row = book.find(&card.name, &Chars::printed(card));
                    mine.push((card.name.clone(), row, 1));
                }
            }
        }
        // The order of the list says nothing.
        mine.sort();
        let sort = |name: &Arc<str>| {
            let card = deck.main.iter().find(|c| c.name == *name).expect("it is from there");
            Sort::of(&Chars::printed(card))
        };
        let sorts = mine.iter().map(|c| sort(&c.0)).collect();
        let (found, past) = (HashMap::new(), Past::default());
        Encoder {
            book,
            found,
            deck: mine,
            sorts,
            past,
            begun: vec![],
            when: None,
            remembers: false,
            peeks: false,
        }
    }

    /// For a network that sees what the opponent did.
    pub fn remembering(self, remembers: bool) -> Self {
        Encoder { remembers, ..self }
    }

    /// For a network that cheats.
    pub fn peeking(self, peeks: bool) -> Self {
        Encoder { peeks, ..self }
    }

    fn row(&mut self, name: &Arc<str>, chars: &Chars) -> u32 {
        if let Some(n) = self.found.get(name) {
            return *n;
        }
        let n = self.book.find(name, chars);
        // Of tokens there can be several with one name.
        if self.book.row(n).identity > 0 {
            self.found.insert(name.clone(), n);
        }
        n
    }

    /// What was picked, once an answer is complete.
    pub fn note(&mut self, picks: &[Pick]) {
        self.begun.extend(picks.iter().filter_map(|p| match p {
            Pick::Choose(c) if *c != Choice::Pass => Some(*c),
            _ => None,
        }));
    }

    /// A spell that was begun this often in one step and is still where it was: each time, it couldn't be paid for with
    /// what was chosen, and was taken back. Whoever goes on trying never loses.
    pub fn is_hopeless(&self, p: &Pick) -> bool {
        const TRIES: usize = 3;
        let Pick::Choose(c @ (Choice::Cast(_) | Choice::CastAs { .. })) = p else { return false };
        self.begun.iter().filter(|b| *b == c).count() >= TRIES
    }

    /// Everything but the options. Also returns which row each object has.
    pub fn state(&mut self, g: &Game, viewer: PlayerId) -> (Input, Places) {
        let o = g.observe(viewer);
        let d = g.decision().expect("somebody is asked");
        let now = Some((o.turn, o.step));
        if self.when != now {
            self.when = now;
            self.begun.clear();
        }
        self.past.see(&o);
        let marks = Marks::of(&o, d);
        let (me, them) = (viewer.index(), 1 - viewer.index());
        let (mut rows, mut places) = (vec![], HashMap::new());
        let mut left: Vec<i32> = self.deck.iter().map(|c| i32::from(c.2)).collect();
        let mut add = |this: &mut Self, v: &ObjectView, group: Group, depth: Option<usize>| {
            let shown = v.face.as_ref().filter(|_| v.face_down).unwrap_or(&v.chars);
            let shown = v.made.as_ref().unwrap_or(shown);
            // An ability is shown as what it comes from.
            let source = v.announced.as_ref().and_then(|a| a.source);
            let from = source.and_then(|s| marks.names.get(&s));
            let (name, chars) = from.map_or((&shown.name, shown), |c| (&c.name, c));
            let card = this.row(name, chars);
            if v.owner == viewer
                && !v.token
                && source.is_none()
                && depth.is_none()
                && let Some(i) = this.deck.iter().position(|c| c.0 == *name)
            {
                left[i] -= 1;
            }
            places.insert(v.id, rows.len() as u32);
            let about = about(v, viewer, group, depth, &marks);
            rows.push(Row { card, group: group as u8, count: 1, about });
        };
        for v in &o.battlefield {
            let mine = v.controller == Some(viewer);
            add(self, v, if mine { Group::MyBoard } else { Group::TheirBoard }, None);
        }
        for v in &o.stack {
            add(self, v, Group::Stack, None);
        }
        for (p, hand, graveyard) in [
            (me, Group::MyHand, Group::MyGraveyard),
            (them, Group::TheirHand, Group::TheirGraveyard),
        ] {
            let p = &o.players[p];
            p.hand.iter().for_each(|v| add(self, v, hand, None));
            p.graveyard.iter().for_each(|v| add(self, v, graveyard, None));
            p.library.iter().for_each(|(at, v)| add(self, v, Group::Other, Some(*at)));
        }
        o.exile.iter().for_each(|v| add(self, v, Group::Exile, None));
        let more = [&o.command, &o.phased_out].into_iter().flatten();
        more.for_each(|v| add(self, v, Group::Other, None));
        for ((_, card, _), n) in self.deck.iter().zip(left.iter().copied()) {
            if n > 0 {
                let mut about = [0; OBJECT];
                about[Group::MyLibrary as usize] = YES;
                about[43] = small(i64::from(n));
                let group = Group::MyLibrary as u8;
                rows.push(Row { card: *card, group, count: n as u8, about });
            }
        }
        let mut globals = globals(g, &o, viewer, d);
        let library = self.library(&left);
        globals.extend(about_game(&Known { o: &o, library, past: &self.past }));
        globals.extend(if self.remembers { remembered(g, viewer) } else { [0.0; MEMORY] });
        let they = PlayerId(1 - viewer.0);
        globals.extend(if self.peeks { truly_holds(g, they) } else { [0.0; HIDDEN] });
        let links = links(&o, &places, rows.len());
        let lasting = links.len();
        let (options, taken) = (vec![], vec![]);
        let weighing = Weighing::new(g, &o, d);
        let input = Input { globals, objects: rows, options, taken, links, lasting };
        (input, Places { rows: places, weighing })
    }

    /// What is worked out about the game, by name.
    pub fn thoughts(&mut self, g: &Game, viewer: PlayerId) -> Vec<(String, f32)> {
        let o = g.observe(viewer);
        let mut left: Vec<i32> = self.deck.iter().map(|c| i32::from(c.2)).collect();
        let own = [&o.battlefield, &o.stack, &o.exile, &o.players[viewer.index()].hand];
        for v in own.into_iter().flatten().chain(&o.players[viewer.index()].graveyard) {
            if v.owner == viewer
                && let Some(i) = self.deck.iter().position(|c| c.0 == v.chars.name)
            {
                left[i] -= 1;
            }
        }
        named(&Known { o: &o, library: self.library(&left), past: &self.past })
    }

    fn library(&self, left: &[i32]) -> Vec<(Sort, f32)> {
        self.sorts.iter().copied().zip(left.iter().map(|n| (*n).max(0) as f32)).collect()
    }

    /// Puts the options for the next pick into an input.
    pub fn options(
        &self,
        g: &Game,
        to: &mut Input,
        places: &Places,
        options: &[Pick],
        taken: &[Pick],
        viewer: PlayerId,
    ) {
        let (weighing, places) = (&places.weighing, &places.rows);
        let place = |e: Entity| e.object().and_then(|o| places.get(&o).copied());
        let pair = |p: &Pick| {
            let [a, b] = entities(p);
            [a.and_then(place), b.and_then(place)]
        };
        to.taken =
            taken.iter().filter(|p| !matches!(p, Pick::Skip(_))).flat_map(pair).flatten().collect();
        to.links.truncate(to.lasting);
        for p in taken {
            let (bond, onto) = match p {
                Pick::Block { attacker, .. } => (Bond::WillBlock, place((*attacker).into())),
                Pick::Attack(_, Entity::Player(p)) => {
                    (Bond::WillAttack, Some(to.objects.len() as u32 + u32::from(*p != viewer)))
                }
                Pick::Attack(_, e) => (Bond::WillAttack, place(*e)),
                _ => continue,
            };
            if let (Some(from), Some(onto)) = (pair(p)[0], onto) {
                to.links.push(Link { bond, from, to: onto });
            }
        }
        let most = options.iter().filter_map(number).max();
        to.options = options
            .iter()
            .map(|p| {
                let mut about = [0i8; OPTION];
                about[kind(p)] = YES;
                if let Some(n) = nth(p) {
                    about[46 + n.min(5)] = YES;
                }
                if let Some(n) = number(p) {
                    about[52] = small(i64::from(n));
                    about[53] = if Some(n) == most { YES } else { 0 };
                    about[54] = if n == 0 { YES } else { 0 };
                }
                for e in entities(p).into_iter().flatten() {
                    match e {
                        Entity::Player(p) if p == viewer => about[55] = YES,
                        Entity::Player(_) => about[56] = YES,
                        Entity::Object(o) if !places.contains_key(&o) => about[57] = YES,
                        Entity::Object(_) => {}
                    }
                }
                if let Pick::Choose(c) = p {
                    about[58] = small(self.begun.iter().filter(|b| *b == c).count() as i64 * 4);
                    if let Choice::Mana(m) | Choice::PayMana(m) | Choice::Spend { kind: m, .. } = c
                    {
                        about[59 + *m as usize] = YES;
                    }
                    if let Choice::CastAs { form, .. } = c {
                        about[match form {
                            Form::Side(n) => 65 + usize::from(*n).min(2),
                            _ => 68,
                        }] = YES;
                    }
                }
                about[SIMPLE_OPTION..].copy_from_slice(&weighing.of(g, p, viewer, taken));
                Choosable { about, objects: pair(p) }
            })
            .collect();
    }
}

/// What the player is asked about, and what is aimed at what.
struct Marks {
    about: Option<ObjId>,
    aimed: [Vec<ObjId>; 2],
    attacking: HashMap<ObjId, bool>,
    blocking: Vec<ObjId>,
    carrying: Vec<ObjId>,
    /// Of what can be seen, for abilities that come from it.
    names: HashMap<ObjId, Arc<Chars>>,
}
impl Marks {
    fn of(o: &Observation, d: &Decision) -> Self {
        let mut aimed = [vec![], vec![]];
        let mut names = HashMap::new();
        let mut sources = vec![];
        for s in &o.stack {
            let Some(a) = &s.announced else { continue };
            let mine = usize::from(s.controller != Some(o.viewer));
            aimed[mine].extend(a.targets.iter().flatten().filter_map(|e| e.object()));
            sources.extend(a.source);
        }
        if !sources.is_empty() {
            let there = o.battlefield.iter().chain(&o.exile).chain(&o.stack);
            for v in there.chain(o.players.iter().flat_map(|p| p.graveyard.iter().chain(&p.hand))) {
                if sources.contains(&v.id) && !v.face_down {
                    names.insert(v.id, v.made.as_ref().unwrap_or(&v.chars).clone());
                }
            }
        }
        Marks {
            about: d.about,
            aimed,
            attacking: o.combat.iter().map(|a| (a.obj, a.blocked == Some(true))).collect(),
            blocking: o.combat.iter().flat_map(|a| a.blockers.iter().copied()).collect(),
            carrying: o.battlefield.iter().filter_map(|v| v.attached?.object()).collect(),
            names,
        }
    }
}

fn about(
    v: &ObjectView,
    viewer: PlayerId,
    group: Group,
    depth: Option<usize>,
    m: &Marks,
) -> [i8; OBJECT] {
    let mut a = [0i8; OBJECT];
    let c = &v.chars;
    let mut set = |i: usize, is: bool| a[i] = if is { YES } else { 0 };
    set(group as usize, true);
    set(10, v.tapped);
    set(11, v.summoning_sick);
    set(12, m.attacking.contains_key(&v.id));
    set(13, m.attacking.get(&v.id) == Some(&true));
    set(14, m.blocking.contains(&v.id));
    set(15, v.token);
    set(16, v.attached.is_some());
    set(17, m.carrying.contains(&v.id));
    set(18, m.aimed[0].contains(&v.id));
    set(19, m.aimed[1].contains(&v.id));
    set(20, v.owner == viewer);
    set(21, v.controller == Some(viewer));
    set(22, v.face_down);
    set(23, m.about == Some(v.id));
    set(24, v.announced.as_ref().is_some_and(|a| a.source.is_some()));
    set(25, c.is(CardType::Creature));
    let words = [
        Keyword::Flying,
        Keyword::Reach,
        Keyword::FirstStrike,
        Keyword::DoubleStrike,
        Keyword::Deathtouch,
        Keyword::Lifelink,
        Keyword::Trample,
        Keyword::Vigilance,
        Keyword::Haste,
        Keyword::Menace,
        Keyword::Defender,
        Keyword::Hexproof,
        Keyword::Indestructible,
    ];
    for (i, k) in words.into_iter().enumerate() {
        set(26 + i, c.has(k));
    }
    let count: u32 = v.counters.values().sum();
    a[39] = small(i64::from(c.power.unwrap_or(0)));
    a[40] = small(i64::from(c.toughness.unwrap_or(0)));
    a[41] = small(i64::from(v.damage));
    a[42] = small(i64::from(count));
    a[43] = 1;
    a[44] = small(v.announced.as_ref().and_then(|a| a.x).unwrap_or(0).into());
    a[45] = depth.map_or(0, |n| small(8 - n.min(8) as i64));
    let of = |n: &str| v.counters.iter().filter(|(k, _)| k.name() == n).map(|(_, n)| *n).sum();
    let (plus, loyalty): (u32, u32) = (of("+1/+1"), of("loyalty"));
    a[46] = small(plus.into());
    a[47] = small(loyalty.into());
    a
}

fn globals(g: &Game, o: &Observation, viewer: PlayerId, d: &Decision) -> Vec<f32> {
    let mut out = vec![0.0f32; SIMPLE_GLOBALS];
    let (me, them) = (viewer.index(), 1 - viewer.index());
    for (n, i) in [me, them].into_iter().enumerate() {
        let (p, at) = (&o.players[i], n * 22);
        let done = g.this_turn(PlayerId(i as u8));
        out[at] = p.life as f32 / 10.0;
        out[at + 1] = f32::from(p.life <= 5);
        out[at + 2] = p.hand_size as f32 / 4.0;
        out[at + 3] = p.library_size as f32 / 20.0;
        out[at + 4] = f32::from(p.library_size == 0);
        out[at + 5] = p.graveyard.len() as f32 / 10.0;
        out[at + 6] = p.lands_played as f32;
        out[at + 7] = p.mulligans as f32 / 2.0;
        out[at + 8] = done.spells as f32 / 2.0;
        out[at + 9] = done.abilities as f32 / 2.0;
        for m in &p.mana {
            out[at + 10 + *m as usize] += 0.5;
        }
        out[at + 16] = p.counters.values().sum::<u32>() as f32 / 4.0;
        let lands = o.battlefield.iter().filter(|v| {
            v.controller == Some(PlayerId(i as u8)) && v.chars.is(CardType::Land) && !v.tapped
        });
        out[at + 17] = lands.count() as f32 / 4.0;
        out[at + 18] = done.drawn as f32 / 2.0;
        out[at + 19] = done.discarded as f32 / 2.0;
        out[at + 20] = done.life_lost as f32 / 4.0;
        out[at + 21] = done.damage as f32 / 4.0;
    }
    out[44] = o.turn as f32 / 10.0;
    out[45] = f32::from(o.active == viewer);
    out[46] = o.stack.len() as f32 / 2.0;
    out[47 + o.step as usize] = 1.0;
    out[59] = f32::from(d.player == viewer);
    out[60] = f32::from(o.monarch == Some(viewer));
    out[61] = f32::from(o.monarch.is_some_and(|p| p != viewer));
    let last = o.stack.last();
    out[62] = f32::from(last.is_some_and(|s| s.controller == Some(viewer)));
    out[63] = f32::from(last.is_some_and(|s| s.controller != Some(viewer)));
    out[PLAIN + d.reason as usize] = 1.0;
    out
}

fn entities(p: &Pick) -> [Option<Entity>; 2] {
    let one = |o: &ObjId| [Some(Entity::Object(*o)), None];
    match p {
        Pick::Take(e) | Pick::Skip(e) | Pick::Assign(e, _) => [Some(*e), None],
        Pick::Attack(a, to) => [Some(Entity::Object(*a)), Some(*to)],
        Pick::Block { blocker, attacker } => {
            [Some(Entity::Object(*blocker)), Some(Entity::Object(*attacker))]
        }
        Pick::Yes | Pick::No | Pick::Number(_) => [None, None],
        Pick::Choose(c) => match c {
            Choice::PlayLand(o)
            | Choice::PlayBack(o)
            | Choice::Cast(o)
            | Choice::Splice(o)
            | Choice::Instead(o)
            | Choice::Object(o)
            | Choice::Undo(o)
            | Choice::Keep(o) => one(o),
            Choice::CastAs { card, .. } => one(card),
            Choice::TurnFaceUp { obj, .. }
            | Choice::Activate { obj, .. }
            | Choice::Ignore { obj, .. }
            | Choice::Door { obj, .. }
            | Choice::Special { obj, .. }
            | Choice::OpeningHand { obj, .. }
            | Choice::Because { obj, .. } => one(obj),
            Choice::Spend { source, .. }
            | Choice::Reduce { source, .. }
            | Choice::Trigger { source, .. } => one(source),
            Choice::Replace { source, on, .. } => {
                [Some(Entity::Object(*source)), on.map(Entity::Object)]
            }
            Choice::Counter { on, .. } => one(on),
            Choice::Player(p) => [Some(Entity::Player(*p)), None],
            _ => [None, None],
        },
    }
}

fn number(p: &Pick) -> Option<u32> {
    match p {
        Pick::Number(n) | Pick::Assign(_, n) | Pick::Choose(Choice::PayGeneric(n)) => Some(*n),
        _ => None,
    }
}

/// Which one of several things that differ only by their number.
fn nth(p: &Pick) -> Option<usize> {
    let Pick::Choose(c) = p else { return None };
    match c {
        Choice::Mode(n)
        | Choice::AlternativeCost(n)
        | Choice::OptionalCost(n)
        | Choice::PayWith(n)
        | Choice::PayPart(n)
        | Choice::Pile(n)
        | Choice::EndEffect(n)
        | Choice::Sticker(n)
        | Choice::TurnFaceUp { way: n, .. }
        | Choice::Ignore { ability: n, .. }
        | Choice::Special { ability: n, .. }
        | Choice::OpeningHand { ability: n, .. }
        | Choice::Because { ability: n, .. }
        | Choice::Counter { kind: n, .. }
        | Choice::Replace { nth: n, .. }
        | Choice::CastWith { cost: n, .. }
        | Choice::Trigger { waiting: n, .. } => Some(*n),
        Choice::Activate { ability: n, .. } => Some(*n as usize),
        Choice::Door { half: n, .. } => Some(usize::from(*n)),
        _ => None,
    }
}

/// What kind of option it is, below 46.
fn kind(p: &Pick) -> usize {
    let c = match p {
        Pick::Yes => return 0,
        Pick::No => return 1,
        Pick::Number(_) => return 2,
        Pick::Take(_) => return 3,
        Pick::Skip(_) => return 4,
        Pick::Attack(..) => return 5,
        Pick::Block { .. } => return 6,
        Pick::Assign(..) => return 7,
        Pick::Choose(c) => c,
    };
    match c {
        Choice::Pass => 8,
        Choice::PlayLand(_) => 9,
        Choice::PlayBack(_) => 10,
        Choice::Cast(_) => 11,
        Choice::CastAs { .. } => 12,
        Choice::Splice(_) => 13,
        Choice::TurnFaceUp { .. } => 14,
        Choice::Activate { .. } => 15,
        Choice::Pay => 16,
        Choice::Spend { .. } => 17,
        Choice::Instead(_) => 18,
        Choice::Player(_) => 19,
        Choice::Mode(_) => 20,
        Choice::AllModes => 21,
        Choice::Ignore { .. } => 22,
        Choice::EndEffect(_) => 23,
        Choice::Offer { .. } => 24,
        Choice::Door { .. } => 25,
        Choice::Special { .. } => 26,
        Choice::Hand { .. } => 27,
        Choice::OpeningHand { .. } => 28,
        Choice::Done => 29,
        Choice::NormalCost => 30,
        Choice::AlternativeCost(_) => 31,
        Choice::CastWith { .. } => 32,
        Choice::OptionalCost(_) => 33,
        Choice::PayMana(_) => 34,
        Choice::PayGeneric(_) => 35,
        Choice::PayLife => 36,
        Choice::Object(_) => 37,
        Choice::Mana(_) => 38,
        Choice::Counter { .. } => 39,
        Choice::Replace { .. } => 40,
        Choice::Trigger { .. } => 41,
        Choice::Pile(_) => 42,
        Choice::Because { .. } => 43,
        Choice::ToZone(_) => 44,
        _ => 45,
    }
}
