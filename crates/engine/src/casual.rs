//! Casual variants, and the cards that are only for them, which stay in the command zone all game:
//! vanguards, schemes, and conspiracies. CR 313 to 315, 902, 904, 905.
//!
//! A game with vanguards or conspiracies needs no options of its own: it is a game for any number of
//! players whose decks bring them along. [CR 902.1, 902.2, 905.3, 905.6]

use crate::{
    actions::Act,
    card::{Ability, CardDef, Chosen},
    commanders::CommanderGame,
    decision::{Kind, Reason},
    eval::Scope,
    event::{Event, Move, MoveCause, simple_move},
    frame::{Frame, Setup},
    rng::Rng,
    state::*,
    types::{CardId, CardType, Entity, ObjId, PlayerId, Supertype},
    view::Chars,
};
use std::sync::Arc;

/// Where the names that a conspiracy with hidden agenda was given are kept. [CR 702.106d]
const NAMES: [&str; 2] = ["name", "other name"];
/// A name as it is offered, and as it is chosen.
type Offered = (Arc<str>, Arc<str>);

impl CardDef {
    /// It is never anywhere else during a game, and controlled by its owner while it is face up
    /// there. [CR 311.2, 312.2, 313.1, 313.2, 314.1, 314.2, 315.3, 400.4b, 408.3]
    pub fn stays_in_command_zone(&self) -> bool {
        use CardType::*;
        let these = [Conspiracy, Phenomenon, Plane, Scheme, Vanguard];
        these.iter().any(|t| self.types.contains(*t))
    }
}
impl Chars {
    /// How many names are secretly chosen for it as it is put into the command zone face down.
    /// [CR 702.106a, 702.106f]
    fn agenda(&self) -> usize {
        let names = |a: &Ability| match a {
            Ability::HiddenAgenda { double } => Some(1 + usize::from(*double)),
            _ => None,
        };
        self.abilities.iter().find_map(names).unwrap_or(0)
    }
}

/// Archenemy.
impl Config {
    /// The first player, the archenemy, against a team of so many others.
    /// [CR 904.1, 904.2, 904.2a, 904.2b]
    pub fn archenemy(others: usize) -> Config {
        let archenemies = vec![PlayerId(0)];
        Config { archenemies, shared_turns: true, ..Config::team_vs_team(&[1, others]) }
    }
    /// Everybody plays for themselves and has schemes. [CR 904.12a, 904.12b]
    pub fn supervillain_rumble(players: usize) -> Config {
        let archenemies = (0..players).map(|i| PlayerId(i as u8)).collect();
        Config { archenemies, ..Config::default() }
    }
    /// A Commander game with an archenemy, whose opponents share a life total.
    /// [CR 904.13a, 904.13b]
    pub fn archenemy_commander(others: usize) -> Config {
        let commander = Some(CommanderGame::Commander);
        Config { commander, shared_life: true, ..Config::archenemy(others) }
    }
    /// How much life this player starts with, or their team.
    /// [CR 103.4e, 119.1e, 904.5, 904.13b]
    pub(crate) fn life_of(&self, p: PlayerId, players: usize) -> i32 {
        let usual = match (self.commander, self.archenemies.contains(&p)) {
            (Some(_), true) => 60,
            (None, true) => 40,
            (Some(_), false) if self.shared_life && !self.archenemies.is_empty() => 60,
            _ => return self.life(players),
        };
        self.starting_life.unwrap_or(usual)
    }
    /// The one player who is the archenemy, if it is one. [CR 103.1b, 904.6, 904.12c]
    pub(crate) fn only_archenemy(&self) -> Option<PlayerId> {
        if let [p] = self.archenemies[..] { Some(p) } else { None }
    }
    /// Whether these players can be the archenemies. [CR 904.2, 904.2a, 904.12b]
    pub(crate) fn check_archenemies(&self, players: usize) -> Result<(), String> {
        let all = &self.archenemies;
        if all.is_empty() {
            return Ok(());
        }
        let Some(p) = self.only_archenemy() else {
            let everybody = (0..players).all(|i| all.contains(&PlayerId(i as u8)));
            return if everybody && all.len() == players && self.teams.is_empty() {
                Ok(())
            } else {
                Err("there is one archenemy, or everybody plays for themselves as one".into())
            };
        };
        let alone = self.teams.get(p.index()).is_some_and(|t| {
            let others: Vec<_> = self.teams.iter().filter(|x| *x != t).collect();
            others.len() + 1 == self.teams.len() && others.windows(2).all(|w| w[0] == w[1])
        });
        if alone { Ok(()) } else { Err("the archenemy plays alone against one team".into()) }
    }
}

impl Game {
    /// Whether it is a card that is always in the command zone.
    pub(crate) fn stays_in_command_zone(&self, kind: &ObjKind) -> bool {
        matches!(kind, ObjKind::Card(c) if self.card(*c).def.stays_in_command_zone())
    }
    /// Those moves out of the command zone don't happen. A scheme deck is a part of it. Dungeons and
    /// emblems, which belong to no deck, never leave it either.
    /// [CR 114.1, 309.2c, 311.2, 312.2, 313.2, 314.2, 315.3, 400.4b]
    pub(crate) fn must_stay(&self, m: &Move) -> bool {
        let o = self.obj(m.obj);
        let within = |z| matches!(z, Zone::Command | Zone::Schemes | Zone::Planes);
        let stays = matches!(o.kind, ObjKind::Dungeon(_) | ObjKind::Emblem(_))
            || self.stays_in_command_zone(&o.kind);
        within(o.zone) && !within(m.to) && stays
    }

    // ---- Vanguard ----

    /// The vanguards of this player. [CR 109.4e, 313.5, 902.6]
    fn vanguards(&self, p: PlayerId) -> impl Iterator<Item = &Chars> {
        let theirs = self.command.iter().filter(move |o| self.obj(**o).controller == Some(p));
        theirs.map(|o| self.chars(*o)).filter(|c| c.is(CardType::Vanguard))
    }
    /// Their starting life total, or that of their team.
    /// [CR 103.4b, 119.1b, 212.1, 313.7, 902.4]
    pub(crate) fn starting_life(&self, p: PlayerId) -> i32 {
        let all = self.sharers(p);
        let more = all.iter().flat_map(|q| self.vanguards(*q)).map(|c| c.life_modifier);
        self.config.life_of(p, self.players.len()) + more.sum::<i32>()
    }
    pub(crate) fn set_starting_life(&mut self) {
        for i in 0..self.players.len() {
            self.players[i].life = self.starting_life(PlayerId(i as u8));
        }
    }
    /// How much larger their starting hand and their maximum hand size are.
    /// [CR 211.1, 313.6, 902.5b]
    pub(crate) fn hand_modifier(&self, p: PlayerId) -> i32 {
        self.vanguards(p).map(|c| c.hand_modifier).sum()
    }
    /// [CR 103.5a, 211.1, 313.6, 902.5, 902.5a]
    pub(crate) fn starting_hand(&self, p: PlayerId) -> u32 {
        (self.config.hand_size as i32 + self.hand_modifier(p)).max(0) as u32
    }

    // ---- Schemes ----

    /// Whether this keyword action is about schemes and can't be done. Only an archenemy sets any in
    /// motion, and only an ongoing one that is face up can be abandoned. [CR 701.32a, 701.33a]
    pub(crate) fn cant_scheme(&self, act: Act, player: PlayerId, what: &[Entity]) -> bool {
        match act {
            Act::SetInMotion => !self.config.archenemies.contains(&player),
            Act::Abandon => !what.iter().filter_map(|e| e.object()).any(|o| {
                let there = self.present(o).is_some_and(|o| o.zone == Zone::Command);
                there && self.is_scheme(o) && self.is_ongoing(o)
            }),
            _ => false,
        }
    }
    fn is_scheme(&self, o: ObjId) -> bool {
        self.chars(o).is(CardType::Scheme)
    }
    fn is_ongoing(&self, o: ObjId) -> bool {
        self.chars(o).supertypes.contains(Supertype::Ongoing)
    }
    /// The schemes that are over: all that aren't ongoing, once no triggered ability of any scheme
    /// is on the stack or waits to be put there.
    /// [CR 205.4h, 314.6, 400.9, 704.6e, 904.10, 904.11]
    pub(crate) fn finished_schemes(&self) -> Vec<Event> {
        let over = |o: &&ObjId| self.is_scheme(**o) && !self.is_ongoing(**o);
        let over: Vec<_> = self.command.iter().filter(over).collect();
        if over.is_empty() {
            return vec![];
        }
        let mut on_stack = self.stack.iter().filter_map(|o| match &self.obj(*o).kind {
            ObjKind::Ability(a) if a.triggered => Some(a.source),
            _ => None,
        });
        let mut waiting = self.triggered.iter().map(|t| t.ability.source);
        if on_stack.any(|o| self.is_scheme(o)) || waiting.any(|o| self.is_scheme(o)) {
            return vec![];
        }
        let under = |o: &ObjId| {
            let m = Move::new(*o, Zone::Schemes, MoveCause::StateBased);
            Event::Move(Move { bottom: true, ..m })
        };
        over.into_iter().map(under).collect()
    }

    // ---- Conspiracies ----

    /// The conspiracies in this player's sideboard. [CR 103.2e, 315.2, 905.4]
    pub(crate) fn conspiracies(&self, p: PlayerId) -> Vec<ObjId> {
        let is =
            |o: &ObjId| self.chars(*o).is(CardType::Conspiracy) && self.obj(*o).in_main.is_none();
        self.player(p).outside.iter().copied().filter(is).collect()
    }
    /// They are put into the command zone, those with hidden agenda face down.
    /// [CR 315.2, 702.106a, 905.4, 905.4a]
    pub(crate) fn conspire(&self, cards: &[ObjId]) -> Vec<Event> {
        let put = |o: &ObjId| match simple_move(*o, Zone::Command, MoveCause::Effect) {
            Event::Move(m) => {
                let face_down = self.agenda_down(self.chars(*o));
                Event::Move(Move { face_down, ..m })
            }
            e => e,
        };
        cards.iter().map(put).collect()
    }
    /// How a card like this is put into the command zone, if that is face down. It has no
    /// characteristics then. [CR 315.5b]
    pub(crate) fn agenda_down(&self, c: &Chars) -> Option<FaceDown> {
        let chars = Arc::new(Chars::none());
        (c.agenda() > 0).then_some(FaceDown { chars, cast: false, manifested: false })
    }
    /// A face-down conspiracy that this player still has to choose a name for, where that is kept,
    /// and the names there are. If it is two, they are different. [CR 702.106a, 702.106b, 702.106f]
    fn unnamed(&self, p: PlayerId) -> Option<(ObjId, &'static str, Vec<Offered>)> {
        self.agendas(p).find_map(|o| {
            let has = self.obj(o).linked.get(&0);
            let has = has.map(|l| l.words.values().collect::<Vec<_>>()).unwrap_or_default();
            let n = has.len();
            if n >= self.face_up_chars(self.obj(o)).agenda() {
                return None;
            }
            let mut all = self.card_names(p, &[], &Scope::new(o, p));
            all.retain(|(_, name)| !has.contains(&&Chosen::Named(name.clone())));
            (!all.is_empty()).then_some((o, NAMES[n], all))
        })
    }
    /// The conspiracies that this player has face down. [CR 109.4g, 315.6, 905.5]
    pub(crate) fn agendas(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + use<'_> {
        self.command.iter().copied().filter(move |o| {
            let o = self.obj(*o);
            o.controller == Some(p) && o.face_down.is_some()
        })
    }
    /// A player secretly chooses names. [CR 702.106a, 702.106b, 702.106f]
    pub(crate) fn name_agendas(&mut self, p: PlayerId) {
        let Some((obj, slot, mut all)) = self.unnamed(p) else { return };
        self.frames.push(Frame::Setup(Setup::Agendas(p)));
        let Some(i) = self.take_choice() else {
            let names = all.into_iter().map(|(name, _)| name).collect();
            let kind = Kind::Name { names };
            return self.ask_about(p, Reason::ChooseWord, kind, Some(obj));
        };
        let word = Some(Chosen::Named(all.swap_remove(i).1));
        let (given, slot) = (0, slot.into());
        self.propose(vec![Event::Link { obj, given, slot, what: vec![], number: None, word }]);
    }
    /// The player whom a conspiracy makes the starting player, if there is one. Of several, one is
    /// chosen at random. [CR 103.1c, 315.5a]
    pub(crate) fn makes_itself_start(&mut self) -> Option<PlayerId> {
        let says = |o: &&ObjId| {
            self.chars(**o).abilities.iter().any(|a| matches!(a, Ability::StartingPlayer))
        };
        let there = self.command.iter().filter(says).filter_map(|o| self.obj(*o).controller);
        let mut all: Vec<_> = there.map(|p| self.primary(p)).collect();
        all.sort();
        all.dedup();
        match all.len() {
            0 | 1 => all.first().copied(),
            n => Some(all[self.rng.below(n)]),
        }
    }
    /// The conspiracies of the player with this number that `viewer` can't tell apart: those that
    /// are face down, and those in the sideboard that could be. [CR 315.7]
    pub(crate) fn unknown_agendas(&self, viewer: PlayerId, i: usize) -> Vec<CardId> {
        let p = PlayerId(i as u8);
        let outside = self.player(p).outside.iter().copied();
        let all = self.agendas(p).chain(outside).map(|o| self.obj(o));
        let unknown = all.filter(|o| !o.known_by.contains(viewer) && o.in_main.is_none());
        let card = |o: &Object| match o.kind {
            ObjKind::Card(c) if self.card(c).printed.agenda() > 0 => Some(c),
            _ => None,
        };
        unknown.filter_map(card).collect()
    }
    /// Give those that `viewer` can't see names that could have been chosen: of cards that their
    /// owner has. [CR 702.106b]
    pub(crate) fn guess_names(&mut self, viewer: PlayerId, rng: &mut Rng) {
        for p in (0..self.players.len()).map(|i| PlayerId(i as u8)) {
            let unknown = |o: &ObjId| !self.obj(*o).known_by.contains(viewer);
            let unknown: Vec<_> = self.agendas(p).filter(unknown).collect();
            for o in unknown {
                // The owner may be about to choose the first one.
                let named = self.obj(o).linked.get(&0).is_some_and(|l| !l.words.is_empty());
                let n = if named { self.face_up_chars(self.obj(o)).agenda() } else { 0 };
                let mine = self.cards.iter().filter(|c| c.owner == p);
                let mut names: Vec<_> = mine.map(|c| c.def.name.clone()).collect();
                names.sort();
                names.dedup();
                rng.shuffle(&mut names);
                let words = NAMES.iter().zip(names).take(n);
                let words = words.map(|(slot, name)| ((*slot).into(), Chosen::Named(name)));
                let links = &mut self.objects.get_mut(o).linked;
                links.entry(0).or_default().words = words.collect();
            }
        }
    }
}
