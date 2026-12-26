//! A concise way to write rules questions as tests.
//!
//! ```
//! use mtg_cards::scenario::*;
//!
//! // Alice attacks with Hill Giant; Bob blocks with two Runeclaw Bears.
//! let mut s = Scenario::new()
//!     .battlefield(A, "Hill Giant")
//!     .battlefield(B, "2 Runeclaw Bear")
//!     .start(A, Step::PrecombatMain);
//! s.attack(&["Hill Giant"]);
//! s.block(&[("Runeclaw Bear", "Hill Giant"), ("Runeclaw Bear#2", "Hill Giant")]);
//! s.divide(&[("Runeclaw Bear", 2), ("Runeclaw Bear#2", 1)]);
//! s.to(Step::EndCombat);
//! assert_eq!(s.names(A, Zone::Graveyard), ["Hill Giant"]);
//! assert_eq!(s.names(B, Zone::Graveyard), ["Runeclaw Bear"]);
//! ```
//!
//! Cards are listed as `"2 Forest; Hill Giant (tapped, sick, damage 1, 2 +1/+1)"`,
//! where the last note means two +1/+1 counters. An
//! object is referred to by name; `#2` picks the second with that name, and
//! `"B's Hill Giant"` the one belonging to B.
//!
//! A face-down permanent is noted as "face down", "manifested", or "cloaked", and goes by the name on
//! the card.
//!
//! While moving forward, players pass priority and decline to attack or block
//! unless the test says otherwise. Any other choice that comes up unscripted is
//! a test failure, so nothing is decided silently.

use crate::sticker_sheets;
use mtg_engine::stickers::Printed;
pub use mtg_engine::{
    Game, GameBuilder, PlacedFaceDown, PlacedOn, Placement,
    decision::{Answer, Choice, Decision, Form, Kind, Next, Reason},
    event::Event,
    state::{Config, First, GameResult, LogEntry, LossReason, ObjKind, Step, Zone},
    types::{CounterKind, Counters, Entity, ManaType, ObjId, PlayerId},
};

use crate::CardDb;
use mtg_engine::{Leader, Leads};
use mtg_engine::{
    card::CardDef,
    drafts::{DraftNote, Noted},
    types::{Color, Flag},
    words::Word,
};
use std::sync::Arc;

pub const A: PlayerId = PlayerId(0);
pub const B: PlayerId = PlayerId(1);
pub const C: PlayerId = PlayerId(2);
pub const D: PlayerId = PlayerId(3);

/// What tests call the players.
const PLAYERS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

/// The player a test calls that.
fn player_named(name: &str) -> Option<PlayerId> {
    PLAYERS.iter().position(|n| *n == name).map(|i| PlayerId(i as u8))
}

/// The position a test starts from.
#[derive(Clone, Debug)]
pub struct Scenario {
    builder: GameBuilder,
    /// The names of what has been placed so far, and whose it is.
    placed: Vec<(PlayerId, String)>,
    /// Cards this test defines itself.
    own: CardDb,
}

impl Default for Scenario {
    fn default() -> Self {
        Self::new()
    }
}

/// `"2 Forest; Hill Giant (tapped)"` as counts, names, and notes.
fn parse_list(list: &str) -> Vec<(usize, &str, Vec<&str>)> {
    let entries = list.split(';').map(str::trim).filter(|e| !e.is_empty());
    // The numbers lit up on an Attraction and circled colors are part of what `CardDb::find` takes.
    let lights = |notes: &str| {
        notes.split(' ').all(|n| n.parse::<u8>().is_ok() || ["W", "U", "B", "R", "G"].contains(&n))
    };
    let parse = |e| {
        let (e, notes) = match str::strip_suffix(e, ')').and_then(|e| e.rsplit_once(" (")) {
            Some((name, notes)) if !lights(notes) => {
                (name, notes.split(',').map(str::trim).collect())
            }
            _ => (e, vec![]),
        };
        match e.split_once(' ').map(|(n, name)| (n.parse(), name)) {
            Some((Ok(n), name)) if CardDb::fixtures().get(e).is_none() => (n, name, notes),
            _ => (1, e, notes),
        }
    };
    entries.map(parse).collect()
}

impl Scenario {
    /// Two players at 20 life with empty zones. Nothing is automatic.
    pub fn new() -> Self {
        Self::with(|_| {})
    }

    /// The same with this many players, who are called A, B, C, and D.
    pub fn of(players: usize) -> Self {
        Self::of_with(players, |_| {})
    }

    pub fn with(change: impl FnOnce(&mut Config)) -> Self {
        Self::of_with(2, change)
    }
    pub fn of_with(players: usize, change: impl FnOnce(&mut Config)) -> Self {
        let mut config = Config {
            first: First::Player(A),
            auto_forced: false,
            record_log: true,
            check_invariants: true,
            ..Config::default()
        };
        change(&mut config);
        let builder = GameBuilder::new(config, players);
        Scenario { builder, placed: vec![], own: CardDb::default() }
    }

    /// Define cards for this test only. Use this where no real card shows what a rule
    /// says.
    pub fn define(mut self, ron: &str) -> Self {
        self.own.add_ron(ron).unwrap();
        self
    }
    fn card(&self, name: &str) -> Arc<CardDef> {
        let card = self.own.find(name).or_else(|| CardDb::fixtures().find(name));
        card.unwrap_or_else(|| panic!("no card {name:?}"))
    }

    fn place(mut self, player: PlayerId, zone: Zone, list: &str) -> Self {
        for (n, name, notes) in parse_list(list) {
            let mut p = Placement::new(player, zone, self.card(name));
            for note in notes {
                match note.split_once(' ') {
                    None if note == "tapped" => p.tapped = true,
                    Some(("face", "down")) => p.face_down = Some(PlacedFaceDown::Cast),
                    None if note == "manifested" => {
                        p.face_down = Some(PlacedFaceDown::Manifested);
                    }
                    None if note == "cloaked" => p.face_down = Some(PlacedFaceDown::Cloaked),
                    None if note == "transformed" => p.transformed = true,
                    None if note == "sick" => p.sick = true,
                    None if note == "commander" => p.leads = Some(Leads(None)),
                    Some(("on", host)) => p.on = Some(self.host(host)),
                    Some(("damage", n)) => p.damage = n.parse().unwrap(),
                    Some((n, kind)) if n.parse::<u32>().is_ok() => {
                        p.counters.insert(CounterKind::new(kind), n.parse().unwrap());
                    }
                    _ => panic!("unknown note {note:?}"),
                }
            }
            for _ in 0..n {
                self.builder = self.builder.place(p.clone());
                self.placed.push((player, name.to_string()));
            }
        }
        self
    }
    /// What "(on [name])" means for an Aura: a player, or something placed before it.
    fn host(&self, name: &str) -> PlacedOn {
        if let Some(p) = player_named(name) {
            return PlacedOn::Player(p);
        }
        let (owner, card) = whose(name);
        let is = |(p, n): &(PlayerId, String)| n == card && owner.is_none_or(|o| o == *p);
        let i = self.placed.iter().position(is);
        PlacedOn::Placed(i.unwrap_or_else(|| panic!("no {name} to enchant yet")))
    }

    /// Permanents, untapped and controlled since before this turn unless noted.
    pub fn battlefield(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Battlefield, list)
    }
    pub fn hand(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Hand, list)
    }
    /// Face up.
    pub fn exile(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Exile, list)
    }
    /// Oldest first, so the last card listed is on top.
    pub fn graveyard(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Graveyard, list)
    }
    /// Top card first. Not shuffled when starting from a position.
    pub fn library(mut self, p: PlayerId, list: &str) -> Self {
        let mut cards = vec![];
        for (n, name, _) in parse_list(list) {
            cards.extend(vec![self.card(name); n]);
        }
        self.builder = self.builder.deck(p, cards);
        self
    }
    /// An Attraction deck, top card first. Not shuffled when starting from a position.
    pub fn attractions(mut self, p: PlayerId, list: &str) -> Self {
        let cards: Vec<_> = list.split(';').map(|name| self.card(name.trim())).collect();
        self.builder = self.builder.attractions(p, cards);
        self
    }
    /// A scheme deck, top card first. Not shuffled when starting from a position.
    pub fn schemes(mut self, p: PlayerId, list: &str) -> Self {
        for (n, name, _) in parse_list(list) {
            let cards = vec![self.card(name); n];
            self.builder = self.builder.schemes(p, cards);
        }
        self
    }
    /// A planar deck, top card first. Not shuffled when starting from a position.
    pub fn planes(mut self, p: PlayerId, list: &str) -> Self {
        for (n, name, _) in parse_list(list) {
            let cards = vec![self.card(name); n];
            self.builder = self.builder.planes(p, cards);
        }
        self
    }
    /// What a player noted as they drafted cards with this name: numbers, or words. [CR 905.2b]
    pub fn notes(mut self, p: PlayerId, card: &str, notes: &str) -> Self {
        let notes = notes.split(';').map(str::trim).map(|n| DraftNote {
            card: card.into(),
            noted: n.parse().map_or_else(|_| Noted::Word(n.into()), Noted::Number),
        });
        self.builder = self.builder.notes(p, notes);
        self
    }
    /// Cards in the ante zone.
    pub fn ante(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Ante, list)
    }
    pub fn vanguard(mut self, p: PlayerId, name: &str) -> Self {
        let card = self.card(name);
        self.builder = self.builder.vanguard(p, card);
        self
    }
    /// Face-up cards that are always in the command zone.
    pub fn command(self, p: PlayerId, list: &str) -> Self {
        self.place(p, Zone::Command, list)
    }
    /// Sticker sheets.
    pub fn stickers(mut self, p: PlayerId, list: &str) -> Self {
        let sheet = |name: &str| {
            sticker_sheets().get(name.trim()).unwrap_or_else(|| panic!("no sheet {name:?}"))
        };
        let sheets: Vec<_> = list.split(';').map(|name| sheet(name).clone()).collect();
        self.builder = self.builder.stickers(p, sheets);
        self
    }
    /// Commanders, in the command zone when starting from a position: `"The Prismatic Piper: Blue"`
    /// with a color chosen for it.
    pub fn commander(mut self, p: PlayerId, list: &str) -> Self {
        for entry in list.split(';').map(str::trim) {
            let (name, color) = entry.split_once(": ").unwrap_or((entry, ""));
            let is = |c: &&Color| format!("{c:?}") == color;
            let color = <Color as Flag>::ALL.iter().find(is).copied();
            let leader = Leader { card: self.card(name), color };
            self.builder = self.builder.commander(p, leader);
            self.placed.push((p, name.to_string()));
        }
        self
    }
    /// Cards outside the game.
    pub fn sideboard(mut self, p: PlayerId, list: &str) -> Self {
        for (n, name, _) in parse_list(list) {
            let cards = vec![self.card(name); n];
            self.builder = self.builder.sideboard(p, cards);
        }
        self
    }
    pub fn life(mut self, p: PlayerId, life: i32) -> Self {
        self.builder = self.builder.life(p, life);
        self
    }

    /// Counters a player has.
    pub fn counters(mut self, p: PlayerId, n: u32, kind: &str) -> Self {
        self.builder = self.builder.counters(p, [(CounterKind::new(kind), n)].into());
        self
    }

    /// Begin at the start of `step` on `active`'s turn, some way into the game.
    pub fn start(self, active: PlayerId, step: Step) -> Play {
        let more = self.own.iter().cloned();
        let builder = self.builder.reference(CardDb::reference().and(more));
        Play::new(builder.start_at(active, step, 5).keep_library_order().build().unwrap())
    }
    /// Begin a new game, with shuffled libraries and opening hands.
    pub fn new_game(self) -> Play {
        Play::new(self.builder.build().unwrap())
    }
}

/// `"B's Hill Giant"` as the player and the rest.
fn whose(name: &str) -> (Option<PlayerId>, &str) {
    match name.split_once("'s ").map(|(who, rest)| (player_named(who), rest)) {
        Some((Some(p), rest)) => (Some(p), rest),
        _ => (None, name),
    }
}
/// `"Hill Giant#2"` as the name and the number.
fn numbered(name: &str) -> (&str, usize) {
    match name.split_once('#') {
        Some((name, n)) => (name, n.parse().unwrap()),
        None => (name, 1),
    }
}

/// A game being played by a test.
#[derive(Clone, Debug)]
pub struct Play {
    pub game: Game,
}

impl Play {
    pub fn new(mut game: Game) -> Self {
        game.run();
        Play { game }
    }

    // ---- Choosing ----

    /// The pending decision.
    #[track_caller]
    pub fn decision(&self) -> &Decision {
        match self.game.decision() {
            Some(d) => d,
            None => panic!("nobody has to choose; result: {:?}", self.game.result()),
        }
    }

    /// Give an answer and continue to the next decision.
    #[track_caller]
    pub fn answer(&mut self, a: Answer) -> &mut Self {
        if let Err(e) = self.game.submit(a.clone()) {
            panic!("{a:?} was rejected: {e}\npending: {:?}", self.game.decision());
        }
        self.game.run();
        self
    }

    /// The next coins come up like this: `true` is a flip that is won, or heads.
    pub fn coins(&mut self, won: &[bool]) -> &mut Self {
        let all: Vec<_> = won.iter().map(|w| (if *w { 1 } else { 2 }, 2)).collect();
        self.game.rig(&all);
        self
    }
    /// The next dice come up like this.
    pub fn dice(&mut self, sides: u32, results: &[u32]) -> &mut Self {
        let all: Vec<_> = results.iter().map(|n| (*n, sides)).collect();
        self.game.rig(&all);
        self
    }

    /// The answer must be refused, leaving the game as it was.
    #[track_caller]
    pub fn refuses(&mut self, a: Answer) -> &mut Self {
        let before = self.game.state_hash();
        assert!(self.game.submit(a.clone()).is_err(), "{a:?} was accepted");
        assert_eq!(self.game.state_hash(), before, "a refused answer changed the game");
        self
    }

    /// The options of a pending choice from a list.
    #[track_caller]
    pub fn options(&self) -> Vec<Choice> {
        match &self.decision().kind {
            Kind::Choose { options, .. } => options.clone(),
            k => panic!("not a choice from a list: {k:?}"),
        }
    }

    #[track_caller]
    pub fn choose(&mut self, c: Choice) -> &mut Self {
        let options = self.options();
        match options.iter().position(|o| *o == c) {
            Some(i) => self.answer(Answer::Choose(i)),
            None => panic!("{c:?} is not offered: {options:?}"),
        }
    }

    /// Answer a yes/no question asked for this reason of this player.
    /// Cast a card from the hand face down, up to where it has to be paid for.
    #[track_caller]
    pub fn cast_face_down(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.priority(p);
        let card = self.find(Zone::Hand, p, card);
        self.choose(Choice::CastAs { card, form: Form::FaceDown })
    }
    /// Cast a card from the hand bestowed, up to where a target has to be chosen.
    #[track_caller]
    pub fn cast_bestowed(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.priority(p);
        let card = self.find(Zone::Hand, p, card);
        self.choose(Choice::CastAs { card, form: Form::Bestowed })
    }
    /// Cast a card from the hand, or else from wherever that is offered, as the nth of the other
    /// things that are printed on it, up to where a target has to be chosen.
    #[track_caller]
    pub fn cast_side(&mut self, p: PlayerId, card: &str, n: u8) -> &mut Self {
        self.priority(p);
        let is = |c: Choice| match c {
            Choice::CastAs { card, form: Form::Side(i) } if i == n => Some(card),
            _ => None,
        };
        self.play_card(p, card, is)
    }
    /// Play a double-faced card as a land with its back face up.
    #[track_caller]
    pub fn play_back(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.priority(p);
        self.play_card(p, card, |c| if let Choice::PlayBack(o) = c { Some(o) } else { None })
    }
    /// Whether a card can be cast in this way now.
    pub fn offers_as(&self, card: &str, form: Form) -> bool {
        let is = |c: &Choice| matches!(c, Choice::CastAs { card: o, form: f } if *f == form && self.card_name(*o) == card);
        self.options().iter().any(is)
    }
    /// Turn a permanent of whoever has priority face up, up to where that has to be paid.
    #[track_caller]
    pub fn turn_up(&mut self, permanent: &str) -> &mut Self {
        let obj = self.permanent(permanent);
        self.choose(Choice::TurnFaceUp { obj, way: 0 })
    }

    /// Unlock half `n` of a Room as a special action, or choose it for an effect.
    #[track_caller]
    pub fn door(&mut self, room: &str, half: u8) -> &mut Self {
        let obj = self.permanent(room);
        self.choose(Choice::Door { obj, half })
    }
    /// Which halves of which Rooms there are to choose now.
    pub fn doors(&self) -> Vec<(ObjId, u8)> {
        let door = |c| if let Choice::Door { obj, half } = c { Some((obj, half)) } else { None };
        self.options().into_iter().filter_map(door).collect()
    }

    /// Take the special action that a card allows, without paying yet.
    #[track_caller]
    pub fn special(&mut self, name: &str) -> &mut Self {
        let all = self.options();
        let is = |c: &&Choice| matches!(c, Choice::Special { obj, .. } if self.name(*obj) == name);
        let choice = all.iter().find(is).copied();
        self.choose(choice.unwrap_or_else(|| panic!("{name} allows none: {all:?}")))
    }
    pub fn allows_special(&self, name: &str) -> bool {
        let is = |c: &Choice| matches!(c, Choice::Special { obj, .. } if self.name(*obj) == name);
        self.options().iter().any(is)
    }
    /// Whether the player with priority may turn it face up.
    #[track_caller]
    pub fn can_turn_up(&self, permanent: &str) -> bool {
        let this = self.permanent(permanent);
        self.options().iter().any(|c| matches!(c, Choice::TurnFaceUp { obj, .. } if *obj == this))
    }

    /// Choose the word to replace in a text, and the one to replace it with: colors, or
    /// land or creature types.
    #[track_caller]
    pub fn words(&mut self, from: &str, to: &str) -> &mut Self {
        assert_eq!(self.decision().reason, Reason::OldWord);
        self.choose(Choice::Word(word(from)));
        assert_eq!(self.decision().reason, Reason::NewWord);
        self.choose(Choice::Word(word(to)))
    }
    /// The card names that can be chosen.
    #[track_caller]
    pub fn card_names(&self) -> Vec<String> {
        match &self.decision().kind {
            Kind::Name { names } => names.iter().map(|n| n.to_string()).collect(),
            k => panic!("not a choice of a card name: {k:?}"),
        }
    }
    /// Choose a card name.
    #[track_caller]
    pub fn pick_name(&mut self, p: PlayerId, chosen: &str) -> &mut Self {
        self.expects(p, Reason::ChooseWord);
        let i = self.card_names().iter().position(|n| n == chosen);
        self.answer(Answer::Choose(i.unwrap_or_else(|| panic!("{chosen} can't be chosen"))))
    }
    /// Choose a color, or a land or creature type.
    #[track_caller]
    pub fn word(&mut self, p: PlayerId, chosen: &str) -> &mut Self {
        self.expects(p, Reason::ChooseWord);
        self.choose(Choice::Word(word(chosen)))
    }

    /// Put a sticker on this, or on nothing for "".
    pub fn sticker_on(&mut self, name: &str) -> &mut Self {
        let reason = self.decision().reason;
        assert_eq!(reason, Reason::StickerOn);
        if name.is_empty() { self.select(&[]) } else { self.select(&[name]) }
    }
    /// Which sticker: the word on it, "8/6", "art", or "ability 2" for the one with that cost.
    pub fn sticker(&mut self, what: &str) -> &mut Self {
        let d = self.decision();
        assert_eq!(d.reason, Reason::WhichSticker);
        let theirs = self.game.observe(d.player).players[d.player.index()].stickers.clone();
        let is = |c: &Choice| {
            let Choice::Sticker(n) = c else { return false };
            let s = &theirs[*n].sticker;
            let called = match &s.what {
                Printed::Name(word) => word.to_string(),
                Printed::PowerToughness(p, t) => format!("{p}/{t}"),
                Printed::Ability(_) => format!("ability {}", s.cost),
                Printed::Art => "art".into(),
            };
            called == what
        };
        let options = self.options();
        let found = options.iter().position(is).unwrap_or_else(|| panic!("no {what}: {options:?}"));
        self.answer(Answer::Choose(found))
    }
    /// After how many words of the name it goes.
    pub fn after_words(&mut self, n: u32) -> &mut Self {
        assert_eq!(self.decision().reason, Reason::WhereInName);
        self.answer(Answer::Number(n))
    }
    pub fn yes_no(&mut self, p: PlayerId, reason: Reason, yes: bool) -> &mut Self {
        self.expects(p, reason);
        self.answer(Answer::YesNo(yes))
    }

    /// Check who has to choose and why.
    #[track_caller]
    pub fn expects(&mut self, p: PlayerId, reason: Reason) -> &mut Self {
        let d = self.decision();
        assert_eq!((d.player, d.reason), (p, reason), "unexpected decision: {d:?}");
        self
    }

    // ---- Moving forward ----

    #[track_caller]
    fn default_answer(&self) -> Answer {
        let d = self.decision();
        match (&d.reason, &d.kind) {
            (Reason::Priority, _) => Answer::Choose(0),
            (Reason::Attackers, _) => Answer::Attack(vec![]),
            (Reason::Blockers, _) => Answer::Block(vec![]),
            (Reason::GraveyardOrder, Kind::Select { from, .. }) => Answer::Select(from.clone()),
            _ => panic!("the test must make this choice: {d:?}"),
        }
    }

    /// Pass and decline until `stop` holds at a decision, or the game ends. Never
    /// stops at a graveyard ordering, which rarely matters.
    #[track_caller]
    fn advance(&mut self, stop: impl Fn(&Game) -> bool) -> &mut Self {
        for _ in 0..10_000 {
            let ordering = |d: &Decision| d.reason == Reason::GraveyardOrder;
            if !self.game.decision().is_some_and(ordering)
                && (self.game.result().is_some() || stop(&self.game))
            {
                return self;
            }
            let a = self.default_answer();
            self.answer(a);
        }
        panic!("the point the test is waiting for never comes");
    }

    /// The player with priority passes.
    #[track_caller]
    pub fn pass(&mut self) -> &mut Self {
        assert_eq!(self.decision().reason, Reason::Priority);
        self.choose(Choice::Pass)
    }

    /// Pass, or decline to attack or block.
    #[track_caller]
    pub fn pass_or_decline(&mut self) -> &mut Self {
        let a = self.default_answer();
        self.answer(a)
    }

    /// Everyone passes until the top of the stack has resolved.
    #[track_caller]
    pub fn resolve(&mut self) -> &mut Self {
        let top = *self.game.stack().last().expect("the stack is empty");
        self.advance(|g| !g.stack().contains(&top))
    }

    /// Continue to the first decision in the next `step`, this turn or later.
    #[track_caller]
    pub fn to(&mut self, step: Step) -> &mut Self {
        let turn = self.game.turn().number;
        let now = (turn, self.game.turn().step);
        self.advance(|g| g.turn().step == step && (g.turn().number, g.turn().step) != now);
        assert!(self.game.result().is_none(), "the game ended: {:?}", self.game.result());
        self
    }

    /// Continue to `step` of a turn of `p` after this one.
    #[track_caller]
    pub fn to_turn(&mut self, p: PlayerId, step: Step) -> &mut Self {
        let turn = self.game.turn().number;
        self.advance(|g| {
            let t = g.turn();
            t.number > turn && t.active == p && t.step == step
        });
        assert!(self.game.result().is_none(), "the game ended: {:?}", self.game.result());
        self
    }

    /// Pass until `p` has priority.
    #[track_caller]
    pub fn priority(&mut self, p: PlayerId) -> &mut Self {
        self.advance(|g| {
            g.decision().is_some_and(|d| d.player == p && d.reason == Reason::Priority)
        })
    }

    // ---- Actions ----

    /// Cast a card, paying with whatever works.
    #[track_caller]
    pub fn cast(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.begin_cast(p, card);
        self.pay()
    }

    /// Pay for the spell or ability being announced, with whatever mana works.
    /// Stops if something other than mana has to be chosen.
    #[track_caller]
    pub fn pay(&mut self) -> &mut Self {
        // A failed announcement takes the spell off the stack again. A payment made
        // during resolution can't fail here, as the option to do so isn't tried.
        let depth = if self.game.resolving().is_some() { 0 } else { self.game.stack().len() };
        fn pay(g: &mut Game, depth: usize) -> bool {
            loop {
                let Some(d) = g.decision() else { return true };
                let other =
                    [Reason::Priority, Reason::ChooseWord, Reason::AfterRoll, Reason::Reroll];
                let (Kind::Choose { options, reverses }, false) =
                    (&d.kind, other.contains(&d.reason))
                else {
                    return g.stack().len() >= depth;
                };
                if options.iter().any(|o| matches!(o, Choice::Player(_))) {
                    return true;
                }
                if d.reason == Reason::SpendMana || reverses.is_none() {
                    let i = options.iter().position(|o| *o == Choice::Pay).unwrap_or(0);
                    g.submit(Answer::Choose(i)).unwrap();
                    g.run();
                    continue;
                }
                for i in 0..options.len() - 1 {
                    let mut trial = g.clone();
                    trial.submit(Answer::Choose(i)).unwrap();
                    trial.run();
                    if pay(&mut trial, depth) {
                        *g = trial;
                        return true;
                    }
                }
                return false;
            }
        }
        assert!(pay(&mut self.game, depth), "no way to pay: {:?}", self.game.decision());
        self
    }

    /// Pay with mana already in the pool, not caring which.
    #[track_caller]
    pub fn spend(&mut self) -> &mut Self {
        self.choose(Choice::Pay);
        while self.game.decision().is_some_and(|d| d.reason == Reason::SpendMana) {
            self.answer(Answer::Choose(0));
        }
        self
    }

    /// Announce a spell and stop where mana abilities may be activated.
    #[track_caller]
    pub fn begin_cast(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.priority(p);
        self.play_card(p, card, |c| if let Choice::Cast(o) = c { Some(o) } else { None })
    }

    /// Cast a card and let it resolve.
    #[track_caller]
    pub fn cast_and_resolve(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.cast(p, card);
        self.resolve()
    }

    #[track_caller]
    pub fn play_land(&mut self, p: PlayerId, card: &str) -> &mut Self {
        self.priority(p);
        self.play_card(p, card, |c| if let Choice::PlayLand(o) = c { Some(o) } else { None })
    }
    /// From hand if it is there, or else from wherever it is offered.
    #[track_caller]
    fn play_card(
        &mut self,
        p: PlayerId,
        card: &str,
        which: impl Fn(Choice) -> Option<ObjId>,
    ) -> &mut Self {
        let named = |c: &Choice| which(*c).is_some_and(|o| self.name(o) == card);
        let offered: Vec<_> = self.options().into_iter().filter(named).collect();
        let hand = self.game.player(p).hand.clone();
        let from_hand = offered.iter().find(|c| which(**c).is_some_and(|o| hand.contains(&o)));
        match from_hand.or(offered.first()) {
            Some(c) => self.choose(*c),
            None => panic!("{card} is not offered: {:?}", self.options()),
        }
    }

    /// Activate the first ability offered of a permanent, or else of a card
    /// elsewhere with that name.
    #[track_caller]
    pub fn activate(&mut self, name: &str) -> &mut Self {
        self.activate_nth(name, 0)
    }
    /// The same for the `n`th (from 0) of those offered.
    #[track_caller]
    pub fn activate_nth(&mut self, name: &str, n: usize) -> &mut Self {
        let who = self.decision().player;
        let zones = [Zone::Battlefield, Zone::Hand, Zone::Graveyard, Zone::Command];
        let found = zones
            .into_iter()
            .find_map(|z| self.find_opt(z, (z != Zone::Battlefield).then_some(who), name));
        let obj = found.unwrap_or_else(|| panic!("no {name}"));
        let options = self.options();
        let mut offered = options
            .into_iter()
            .filter(|c| matches!(c, Choice::Activate { obj: o, .. } if *o == obj));
        match offered.nth(n) {
            Some(c) => self.choose(c),
            None => panic!("{name} has no such ability to activate now"),
        }
    }
    /// Whether the player with priority may activate an ability of this permanent.
    #[track_caller]
    pub fn can_activate(&self, permanent: &str) -> bool {
        let x = self.permanent(permanent);
        self.options().iter().any(|c| matches!(c, Choice::Activate { obj, .. } if *obj == x))
    }

    /// Players ("A", "B") and objects to choose from, by name.
    #[track_caller]
    pub fn candidates(&self) -> Vec<String> {
        match &self.decision().kind {
            Kind::Select { from, .. }
            | Kind::Gather { from, .. }
            | Kind::Divide { among: from, .. } => {
                from.iter().map(|e| self.entity_name(*e)).collect()
            }
            k => panic!("not a selection: {k:?}"),
        }
    }
    fn entity_name(&self, e: Entity) -> String {
        match e {
            Entity::Player(p) => PLAYERS[p.index()].into(),
            Entity::Object(o) => self.name(o),
        }
    }
    #[track_caller]
    fn entity(&self, name: &str) -> Entity {
        player_named(name).map_or_else(|| self.permanent(name).into(), Entity::Player)
    }
    /// The candidate of the pending selection with this name. `#2` is the second
    /// among the candidates, and `B's` means its controller, or else its owner.
    #[track_caller]
    fn candidate(&self, name: &str) -> Entity {
        let (Kind::Select { from, .. }
        | Kind::Gather { from, .. }
        | Kind::Divide { among: from, .. }) = &self.decision().kind
        else {
            panic!("not a selection: {:?}", self.decision())
        };
        let (who, plain) = whose(name);
        let (plain, nth) = numbered(plain);
        let fits = |e: &&Entity| {
            let of = |o| {
                let o = self.game.object(o).unwrap();
                o.controller.unwrap_or(o.owner)
            };
            self.entity_name(**e) == plain
                && who.is_none_or(|w| e.object().is_some_and(|o| of(o) == w))
        };
        match from.iter().filter(fits).nth(nth - 1) {
            Some(e) => *e,
            None => panic!("{name} is not among {:?}", self.candidates()),
        }
    }
    /// Answer a selection.
    #[track_caller]
    pub fn select(&mut self, names: &[&str]) -> &mut Self {
        let v = names.iter().map(|n| self.candidate(n)).collect();
        self.answer(Answer::Select(v))
    }
    /// Choose the targets for one instance of the word "target".
    #[track_caller]
    pub fn target(&mut self, names: &[&str]) -> &mut Self {
        assert!(
            matches!(self.decision().reason, Reason::Targets | Reason::NewTargets),
            "not choosing targets: {:?}",
            self.decision()
        );
        self.select(names)
    }
    /// Cast with one target and pay.
    #[track_caller]
    pub fn cast_at(&mut self, p: PlayerId, card: &str, target: &str) -> &mut Self {
        self.begin_cast(p, card).target(&[target]).pay()
    }
    #[track_caller]
    pub fn x(&mut self, x: u32) -> &mut Self {
        assert_eq!(self.decision().reason, Reason::X);
        self.answer(Answer::Number(x))
    }
    /// Choose a mode, counting from 0.
    #[track_caller]
    pub fn mode(&mut self, i: usize) -> &mut Self {
        self.choose(Choice::Mode(i))
    }
    /// Put this source's waiting triggered ability on the stack next.
    #[track_caller]
    pub fn trigger(&mut self, source: &str) -> &mut Self {
        assert_eq!(self.decision().reason, Reason::TriggerOrder);
        let of =
            |c: &&Choice| matches!(c, Choice::Trigger { source: o, .. } if self.name(*o) == source);
        let c = *self.options().iter().find(of).unwrap_or_else(|| panic!("no {source}"));
        self.choose(c)
    }

    /// Apply the replacement or prevention effect of this next, of those that can be.
    #[track_caller]
    pub fn replace(&mut self, p: PlayerId, source: &str) -> &mut Self {
        self.expects(p, Reason::Replacement);
        let of =
            |c: &&Choice| matches!(c, Choice::Replace { source: o, .. } if self.name(*o) == source);
        let c = *self.options().iter().find(of).unwrap_or_else(|| panic!("no {source}"));
        self.choose(c)
    }

    /// Whether the player with priority is offered this card to cast or play.
    #[track_caller]
    pub fn offers(&self, card: &str) -> bool {
        self.options().iter().any(|c| match c {
            Choice::Cast(o) | Choice::PlayLand(o) => self.card_name(*o) == card,
            _ => false,
        })
    }

    /// Go to the declaration of attackers and attack the other player.
    #[track_caller]
    pub fn attack(&mut self, attackers: &[&str]) -> &mut Self {
        self.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::Attackers));
        let defender = self.game.next_player(self.decision().player);
        let v = attackers.iter().map(|a| (self.permanent(a), defender.into())).collect();
        self.answer(Answer::Attack(v))
    }

    /// Creatures that may be declared as attackers now or later this turn.
    #[track_caller]
    pub fn can_attack(&self) -> Vec<String> {
        let mut s = self.clone();
        s.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::Attackers));
        match &s.decision().kind {
            Kind::Attack(p) => {
                let mut v: Vec<_> = p.pairs.iter().map(|x| x.0).collect();
                v.dedup();
                v.into_iter().map(|o| s.name(o)).collect()
            }
            _ => unreachable!(),
        }
    }

    /// The same, naming what each attacks: a planeswalker, a battle, or a player.
    #[track_caller]
    pub fn attack_at(&mut self, attackers: &[(&str, &str)]) -> &mut Self {
        self.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::Attackers));
        let v = attackers.iter().map(|(a, d)| (self.permanent(a), self.entity(d))).collect();
        self.answer(Answer::Attack(v))
    }

    /// All legal answers to the question, once it is about attackers or blockers. Each is
    /// like "Memnite, Hill Giant" for attackers, and "Memnite > Hill Giant" for blocks.
    /// What is attacked is named the same way unless it is the other player.
    #[track_caller]
    pub fn legal(&self) -> Vec<String> {
        let mut s = self.clone();
        let combat = |r| matches!(r, Reason::Attackers | Reason::Blockers);
        s.advance(|g| g.decision().is_some_and(|d| combat(d.reason)));
        let d = s.decision();
        let other = Entity::Player(s.game.next_player(d.player));
        let pair = |(c, of): (ObjId, Entity)| match of {
            Entity::Object(o) => format!("{} > {}", s.name(c), s.name(o)),
            _ if of == other => s.name(c),
            _ => format!("{} > {of:?}", s.name(c)),
        };
        let (mut out, mut todo) = (vec![], vec![vec![]]);
        while let Some(picks) = todo.pop() {
            let v: Vec<_> = match d.next(&picks) {
                Next::Pick(options) => {
                    todo.extend((0..options.len()).map(|i| [&picks[..], &[i]].concat()));
                    continue;
                }
                Next::Done(Answer::Attack(v)) => v,
                Next::Done(Answer::Block(v)) => v.into_iter().map(|(b, a)| (b, a.into())).collect(),
                Next::Done(_) => unreachable!(),
            };
            out.push(v.into_iter().map(pair).collect::<Vec<_>>().join(", "));
        }
        out.sort();
        out
    }

    /// What this creature can block, looked at by itself.
    #[track_caller]
    pub fn can_block(&self, blocker: &str) -> Vec<String> {
        let mut s = self.clone();
        s.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::Blockers));
        let b = s.permanent(blocker);
        let Kind::Block(p) = &s.decision().kind else { unreachable!() };
        let its = p.pairs.iter().filter(|x| x.0 == b);
        its.filter_map(|x| x.1.object()).map(|a| s.name(a)).collect()
    }

    /// Go to the declaration of blockers: pairs of blocker and attacker.
    #[track_caller]
    pub fn block(&mut self, blocks: &[(&str, &str)]) -> &mut Self {
        self.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::Blockers));
        let v = blocks.iter().map(|(b, a)| (self.permanent(b), self.permanent(a))).collect();
        self.answer(Answer::Block(v))
    }

    /// Divide combat damage, or an amount among targets just chosen. Those not
    /// mentioned get none.
    #[track_caller]
    pub fn divide(&mut self, amounts: &[(&str, u32)]) -> &mut Self {
        if self.decision().reason != Reason::DivideAmongTargets {
            self.advance(|g| g.decision().is_some_and(|d| d.reason == Reason::CombatDamage));
        }
        let Kind::Divide { among, .. } = &self.decision().kind else { unreachable!() };
        let mut v = vec![0; among.len()];
        for (name, n) in amounts {
            let o = self.candidate(name);
            v[among.iter().position(|x| *x == o).expect("a possible recipient")] = *n;
        }
        self.answer(Answer::Divide(v));
        if self.game.result().is_some() { self } else { self.advance(|_| true) }
    }

    // ---- Looking ----

    fn find_opt(&self, zone: Zone, owner: Option<PlayerId>, name: &str) -> Option<ObjId> {
        let (who, name) = whose(name);
        let (who, (name, nth)) = (who.or(owner), numbered(name));
        let players: Vec<_> = match (zone, who) {
            (Zone::Library | Zone::Hand | Zone::Graveyard, None) => {
                (0..self.game.players().len()).map(|i| PlayerId(i as u8)).collect()
            }
            (_, w) => vec![w.unwrap_or(A)],
        };
        let mut ids: Vec<ObjId> =
            players.iter().flat_map(|p| self.game.zone(zone, *p)).copied().collect();
        ids.sort();
        ids.retain(|o| {
            let x = self.game.object(*o).unwrap();
            self.card_name(*o) == name && who.is_none_or(|w| x.controller.unwrap_or(x.owner) == w)
        });
        ids.get(nth.checked_sub(1).unwrap()).copied()
    }

    #[track_caller]
    pub fn find(&self, zone: Zone, owner: PlayerId, name: &str) -> ObjId {
        self.find_opt(zone, Some(owner), name)
            .unwrap_or_else(|| panic!("no {name} of {owner:?} in {zone:?}"))
    }

    /// A permanent, by name.
    #[track_caller]
    pub fn permanent(&self, name: &str) -> ObjId {
        self.find_opt(Zone::Battlefield, None, name)
            .unwrap_or_else(|| panic!("no {name} on the battlefield"))
    }

    /// An ability on the stack is called "[source] ability".
    pub fn name(&self, id: ObjId) -> String {
        match self.game.object(id).map(|o| &o.kind) {
            Some(ObjKind::Ability(a)) => format!("{} ability", self.name(a.source)),
            _ => self.card_name(id).to_string(),
        }
    }
    /// What is face down goes by the name on the card.
    fn card_name(&self, id: ObjId) -> &str {
        let face_down = self.game.object(id).is_some_and(|o| o.is_face_down());
        let chars = if face_down { self.game.printed(id) } else { self.game.chars(id) };
        &chars.name
    }
    /// Names on the stack, bottom first.
    pub fn stack(&self) -> Vec<String> {
        self.game.stack().iter().map(|o| self.name(*o)).collect()
    }

    /// Names in a zone in order. For shared zones, those `p` controls (or owns).
    pub fn names(&self, p: PlayerId, zone: Zone) -> Vec<String> {
        let ids = self.game.zone(zone, p).iter();
        ids.filter(|o| {
            let o = self.game.object(**o).unwrap();
            o.controller.unwrap_or(o.owner) == p
        })
        .map(|o| self.name(*o))
        .collect()
    }

    pub fn life(&self, p: PlayerId) -> i32 {
        self.game.player(p).life
    }
    #[track_caller]
    pub fn tapped(&self, permanent: &str) -> bool {
        self.game.object(self.permanent(permanent)).unwrap().tapped
    }
    #[track_caller]
    pub fn damage(&self, permanent: &str) -> u32 {
        self.game.object(self.permanent(permanent)).unwrap().damage
    }
    /// Mana in a player's pool.
    pub fn mana(&self, p: PlayerId) -> Vec<ManaType> {
        self.game.player(p).mana.iter().map(|m| m.kind).collect()
    }
    pub fn result(&self) -> Option<&GameResult> {
        self.game.result()
    }

    /// Every event so far, one simultaneous batch at a time.
    pub fn batches(&self) -> impl Iterator<Item = &Vec<Event>> {
        self.game.log().iter().filter_map(|e| match e {
            LogEntry::Events(v) => Some(v),
            LogEntry::Decision { .. } => None,
        })
    }
    /// The steps that have begun so far.
    pub fn steps(&self) -> Vec<Step> {
        let step =
            |e: &Event| if let Event::StepBegins { step, .. } = e { Some(*step) } else { None };
        self.batches().flatten().filter_map(step).collect()
    }
}

fn word(s: &str) -> Word {
    match s.parse() {
        Ok(t) => Word::Subtype(t),
        Err(_) => Word::Color(match s {
            "white" => Color::White,
            "blue" => Color::Blue,
            "black" => Color::Black,
            "red" => Color::Red,
            "green" => Color::Green,
            s => panic!("not a word: {s}"),
        }),
    }
}
