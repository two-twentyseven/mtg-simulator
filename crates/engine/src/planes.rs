//! Planechase: planar decks, the planar die, and planeswalking. CR 311, 312, 701.31, 901.
//!
//! Face-up planes and phenomena are controlled by the planar controller, which is settled anew as
//! each turn begins and as players leave.

use crate::{
    actions::Act,
    announce::Means,
    card::{Cost, Effect, Effects, Ref},
    decision::Choice,
    eval::Scope,
    event::{Event, Move, MoveCause},
    frame::{Frame, Setup},
    kinds::Has,
    resolve::Run,
    state::{Config, Game, ObjKind, Object, Pending, Zone},
    types::{CardType, ManaCost, ManaSymbol, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// A face of the planar die. [CR 107.11, 107.12, 901.3a]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum PlanarFace {
    /// Four of the six.
    Blank,
    Chaos,
    Planeswalker,
}

/// Which decks a Planechase game is played with. [CR 901.3, 901.12a, 901.15, 901.15a]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum PlanarDecks {
    /// Each player has one.
    Each,
    /// Everybody uses the same one: those that the decks bring along, together.
    One,
}

impl Game {
    fn is_planar_card(&self, kind: &ObjKind) -> bool {
        let is =
            |c: &ObjKind, t| matches!(c, ObjKind::Card(c) if self.card(*c).def.types.contains(t));
        is(kind, CardType::Plane) || is(kind, CardType::Phenomenon)
    }
    /// Whether it is a plane or a phenomenon.
    pub(crate) fn is_planar(&self, o: ObjId) -> bool {
        self.config.planechase.is_some()
            && self.object(o).is_some_and(|o| self.is_planar_card(&o.kind))
    }
    /// The planes and phenomena that are face up.
    pub(crate) fn face_up_planes(&self) -> impl Iterator<Item = ObjId> {
        self.command.iter().copied().filter(|o| self.is_planar(*o))
    }
    /// Whose list has the planar deck of this player. [CR 901.15c]
    pub(crate) fn planar_deck_of(&self, p: PlayerId) -> PlayerId {
        if self.config.planechase == Some(PlanarDecks::One) { PlayerId(0) } else { p }
    }

    // ---- The planar controller ----

    /// The active player, or the next one after them if they have left the game. Of a team that
    /// shares its turns, its primary player. [CR 311.5, 312.4, 800.4p, 901.6, 901.12b]
    pub(crate) fn planar_controller(&self) -> Option<PlayerId> {
        self.players_from(self.turn.active).map(|p| self.primary(p)).next()
    }
    /// The one for whom this player planeswalks, if they may: themselves, or somebody they share
    /// the turn with. In a Grand Melee there can be several.
    /// [CR 701.31a, 901.12, 901.12d, 901.14, 901.14a]
    pub(crate) fn planeswalker(&self, p: PlayerId) -> Option<PlayerId> {
        self.config.planechase?;
        let away = self.turns_away().filter_map(|(_, a)| self.players_from(a.turn.active).next());
        let mut all = self.planar_controller().into_iter().chain(away);
        all.find(|q| *q == p || self.config.shared_turns && self.same_side(p, *q))
    }
    /// No effect does this, so it is where the layers begin.
    fn give_plane(&mut self, plane: ObjId, to: Option<PlayerId>) {
        let o = self.objects.get_mut(plane);
        (o.controller, o.first_controller) = (to, to);
        self.objects.unsettle();
    }
    /// What the old planar controller has face up is controlled by the new one, who also owns the
    /// planar deck if there is only one. [CR 108.3a, 109.4d, 901.15b]
    pub(crate) fn hand_over_planes(&mut self, from: Option<PlayerId>, to: Option<PlayerId>) {
        let Some(to) = to.filter(|_| self.config.planechase.is_some()) else { return };
        for o in self.face_up_planes().collect::<Vec<_>>() {
            if self.obj(o).controller == from {
                self.give_plane(o, Some(to));
            }
        }
        if self.config.planechase == Some(PlanarDecks::One) {
            let deck = self.zone(Zone::Planes, to).to_vec();
            for o in self.face_up_planes().chain(deck).collect::<Vec<_>>() {
                self.objects.get_mut(o).owner = to;
            }
        }
        self.objects.unsettle();
    }

    // ---- The beginning ----

    /// The players who begin with a plane: whoever takes a first turn. [CR 103.7, 901.5, 901.14a]
    fn first_controllers(&self) -> Vec<PlayerId> {
        match self.config.planechase {
            None => vec![],
            Some(_) if self.config.turn_markers => self.first_holders(),
            Some(_) => self.planar_controller().into_iter().collect(),
        }
    }
    /// The nth of them turns the top card of their planar deck face up, if there are so many.
    /// Nothing triggers, since nobody planeswalks. [CR 103.7, 901.5]
    pub(crate) fn turn_up_starting_plane(&mut self, n: usize) -> bool {
        let Some(p) = self.first_controllers().get(n).copied() else { return false };
        self.hand_over_planes(None, Some(p));
        let deck = self.zone(Zone::Planes, p);
        // In a subgame, there may be none.
        let any = deck.iter().any(|o| self.chars(*o).is(CardType::Plane));
        let Some(top) = deck.last().copied().filter(|_| any) else {
            self.frames.push(Frame::Setup(Setup::Planes(n + 1)));
            return true;
        };
        self.frames.push(Frame::Setup(Setup::StartingPlane(n)));
        let up = Move::new(top, Zone::Command, MoveCause::Effect);
        self.propose(vec![Event::Move(Move { by: Some(p), ..up })]);
        true
    }
    /// A phenomenon is put on the bottom again, and the next card is turned face up.
    /// [CR 103.7, 901.5]
    pub(crate) fn check_starting_plane(&mut self, n: usize) {
        let up = self.face_up_planes().last();
        if let Some(o) = up {
            self.give_plane(o, self.first_controllers().get(n).copied());
        }
        let again = up.filter(|o| self.chars(*o).is(CardType::Phenomenon));
        self.frames.push(Frame::Setup(Setup::Planes(if again.is_some() { n } else { n + 1 })));
        if let Some(o) = again {
            let down = Move::new(o, Zone::Planes, MoveCause::Effect);
            self.propose(vec![Event::Move(Move { bottom: true, ..down })]);
        }
    }

    // ---- The planar die ----

    /// A player can roll it as a special action during their main phase. That costs as much mana as
    /// the number of times they have done so this turn. [CR 116.2i, 901.9, 901.12d]
    pub(crate) fn planar_rolls(&self, p: PlayerId, means: &Means) -> Option<Choice> {
        if self.config.planechase.is_none() || !self.is_sorcery_time(p) {
            return None;
        }
        let (cost, scope) = (self.player(p).planar_rolls, Scope::new(Object::RULES, p));
        let can = self.could_pay_with(p, &Self::planar_cost(cost), &scope, means);
        can.then_some(Choice::RollPlanarDie { cost })
    }
    pub(crate) fn planar_cost(n: u32) -> Vec<Cost> {
        let mana = || Cost::Mana(ManaCost(vec![ManaSymbol::Generic(n)]));
        if n == 0 { vec![] } else { vec![mana()] }
    }
    /// What this player rolls. [CR 901.3a]
    pub(crate) fn planar_roll(&mut self, player: PlayerId, special: bool) -> Event {
        let face = match self.rng.below(6) {
            0 => PlanarFace::Planeswalker,
            1 => PlanarFace::Chaos,
            _ if self.working(&[Has::BlankIsChaos]).next().is_some() => PlanarFace::Chaos,
            _ => PlanarFace::Blank,
        };
        Event::PlanarDie { player, face, special }
    }
    /// Chaos ensues if that symbol was rolled. For the other one there is an ability in `rules.ron`.
    /// [CR 311.7, 901.9a, 901.9b]
    pub(crate) fn after_planar_roll(&self) -> Vec<Event> {
        let chaos = self.committed.iter().filter_map(|e| match e {
            Event::PlanarDie { player, face: PlanarFace::Chaos, .. } => Some(*player),
            _ => None,
        });
        let ensues = |player: PlayerId| {
            let near = |o: &ObjId| self.reaches_plane(player, *o);
            let what = self.face_up_planes().filter(near).collect();
            Event::Did { act: Act::ChaosEnsues, player, what, amount: 0, to: None }
        };
        chaos.map(ensues).collect()
    }

    /// The cards of planar decks that have been revealed for chaos to ensue for them. [CR 311.7]
    pub(crate) fn revealed_planes(&self, events: &[Event]) -> Vec<ObjId> {
        let all = events.iter().filter_map(|e| match e {
            Event::Did { act: Act::ChaosEnsues, what, .. } => Some(what),
            _ => None,
        });
        all.flatten().copied().filter(|o| self.obj(*o).zone == Zone::Planes).collect()
    }
    /// All planar decks are shuffled. [CR 103.3a, 311.2, 901.4]
    pub(crate) fn shuffle_planes(&self) -> Vec<Event> {
        let n = if self.config.planechase == Some(PlanarDecks::One) { 1 } else { usize::MAX };
        let zone = Zone::Planes;
        let has = |p: &PlayerId| !self.zone(zone, *p).is_empty();
        let who = self.apnap().take(n).filter(has);
        who.map(|player| Event::ShuffleDeck { player, zone }).collect()
    }

    // ---- Planeswalking ----

    /// Those whose phenomenon is over, since no triggered ability of it is left. It is about the
    /// turn that the game goes on with. [CR 312.7, 704.6f]
    pub(crate) fn leaves_phenomenon(&self) -> Option<PlayerId> {
        let p = self.planar_controller().filter(|_| self.config.planechase.is_some())?;
        let over = |o: &ObjId| {
            let theirs = self.obj(*o).controller == Some(p);
            theirs && self.chars(*o).is(CardType::Phenomenon) && !self.has_triggered(*o)
        };
        self.face_up_planes().any(|o| over(&o)).then_some(p)
    }
    /// A rule of the game has them planeswalk. [CR 704.6f]
    pub(crate) fn planeswalk(&mut self, p: PlayerId) {
        let walk = crate::token::act(Act::Planeswalk, Ref::This);
        let run = Run::afterwards(Scope::new(Object::RULES, p), [walk].into());
        self.frames.push(Frame::Run(Box::new(run)));
    }

    // ---- Players leaving ----

    /// The face-up planes and phenomena that are about to leave the game with these players, each
    /// with who will be its controller then. [CR 901.10]
    pub(crate) fn planes_leaving(&self, players: &[PlayerId]) -> Vec<(ObjId, PlayerId)> {
        let next = |p: PlayerId| self.players_from(p).next().map(|q| self.primary(q));
        // The communal deck stays with the next planar controller.
        let stays = self.config.planechase != Some(PlanarDecks::Each);
        let own = self.face_up_planes().filter(|o| !stays && players.contains(&self.obj(*o).owner));
        own.filter_map(|o| {
            let by = self.obj(o).controller?;
            let ends = !self.is_playing(by) && self.takes_a_marker_along();
            let next = next(by)?;
            (!ends).then_some((o, next))
        })
        .collect()
    }
    /// Who the planar controller is once this player has left. [CR 311.5, 800.4p]
    fn planar_controller_after(&self, p: PlayerId) -> Option<PlayerId> {
        let next = || self.players_from(p).next().map(|q| self.primary(q));
        if self.config.turn_markers { next() } else { self.planar_controller() }
    }
    /// Somebody who is about to leave controls the abilities of phenomena no longer. The new planar
    /// controller does, even of one that is resolving. [CR 901.10b]
    pub(crate) fn hand_over_phenomena(&mut self, p: PlayerId) {
        let theirs = |o: ObjId| self.obj(o).controller == Some(p);
        let away = self.face_up_planes().any(theirs) && self.takes_a_marker_along();
        let next = self.planar_controller_after(p).filter(|_| self.config.planechase.is_some());
        let Some(next) = next.filter(|_| !away) else { return };
        let of_phenomenon = |g: &Game, o: ObjId| g.chars(o).is(CardType::Phenomenon);
        for id in self.stack.clone() {
            let o = self.obj(id);
            let ObjKind::Ability(a) = &o.kind else { continue };
            if o.controller == Some(p) && of_phenomenon(self, a.source) {
                let o = self.objects.get_mut(id);
                (o.controller, o.first_controller, o.owner) = (Some(next), Some(next), next);
                for f in &mut self.frames {
                    match f {
                        Frame::Run(r) if r.resolving() == Some(id) => r.now_by(next),
                        _ => {}
                    }
                }
            }
        }
        let waiting = |t: &Pending| t.controller == p && of_phenomenon(self, t.ability.source);
        let waiting: Vec<_> = self.triggered.iter().map(waiting).collect();
        for (t, theirs) in self.triggered.iter_mut().zip(waiting) {
            if theirs {
                t.controller = next;
            }
        }
    }
    /// Before a player leaves: somebody else is the planar controller then. But if there will be
    /// fewer turn markers, what they control is put away, and nobody has planeswalked.
    /// [CR 800.4p, 901.14b]
    pub(crate) fn before_leaving(&mut self, p: PlayerId) {
        if self.config.planechase.is_none() {
            return;
        }
        let theirs = |o: &ObjId| self.obj(*o).controller == Some(p);
        let theirs: Vec<_> = self.face_up_planes().filter(theirs).collect();
        if !theirs.is_empty() && self.takes_a_marker_along() {
            return self.put_planes_away(p);
        }
        self.hand_over_planes(Some(p), self.planar_controller_after(p));
    }
    /// What the planar controller of this player's turn has face up is put on the bottom of a planar
    /// deck, but nobody planeswalks. [CR 901.14b]
    pub(crate) fn put_planes_away(&mut self, active: PlayerId) {
        let by = if self.is_playing(active) { None } else { self.players_from(active).next() };
        let theirs = |o: &ObjId| [Some(active), by].contains(&self.obj(*o).controller);
        for o in self.face_up_planes().filter(theirs).collect::<Vec<_>>() {
            let down = Move::new(o, Zone::Planes, MoveCause::Left);
            self.move_object(&mut Move { bottom: true, ..down });
        }
    }
    /// The marker of this player's turn is removed. The plane stays if there is another turn without
    /// one, since the planar controller of that turn had left the game.
    pub(crate) fn planes_of_a_marker(&mut self, active: PlayerId) {
        if self.config.planechase.is_none() {
            return;
        }
        let away = self.turns_away().filter_map(|(_, a)| self.players_from(a.turn.active).next());
        let all: Vec<_> = self.planar_controller().into_iter().chain(away).collect();
        let bare = |p: &PlayerId| self.face_up_planes().all(|o| self.obj(o).controller != Some(*p));
        let to = all.into_iter().find(bare);
        let from = self.players_from(active).next();
        match to {
            Some(_) => self.hand_over_planes(from, to),
            None => self.put_planes_away(active),
        }
    }
    /// They planeswalk away from what leaves. [CR 701.31d, 901.11b]
    pub(crate) fn away_from(&self, leaving: &[(ObjId, PlayerId)]) -> Vec<Event> {
        let mut who: Vec<_> = leaving.iter().map(|(_, p)| *p).collect();
        who.sort();
        who.dedup();
        let away = |player| {
            let what = leaving.iter().filter(|(_, p)| *p == player).map(|(o, _)| *o).collect();
            Event::Did { act: Act::PlaneswalkAway, player, what, amount: 0, to: None }
        };
        who.into_iter().map(away).collect()
    }
    /// The planes that left are what the planar controller planeswalks away from. If one of them
    /// wasn't a phenomenon, planeswalking abilities on the stack are gone.
    /// [CR 701.31c, 701.31d, 901.10, 901.10a, 901.11a, 901.11b]
    pub(crate) fn after_leaving(&mut self, gone: Vec<(ObjId, PlayerId)>) -> Vec<Event> {
        static ONWARD: LazyLock<Effects> = LazyLock::new(|| {
            let read = ron::Options::default()
                .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
                .from_str(
                    r##"[
                        Move(what: TopOf(Planes, You), to: Command, slot: "#to"),
                        If(cond: Compare(Count(Slot("#to")), Ge, N(1)), then: [
                            Did(act: Planeswalk, who: You, what: Slot("#to")),
                        ]),
                    ]"##,
                );
            read.expect("valid")
        });
        let mut controllers: Vec<_> = gone.iter().map(|(_, p)| *p).collect();
        controllers.sort();
        controllers.dedup();
        let playing = |p: &PlayerId| self.is_playing(*p) && self.result.is_none();
        controllers.retain(playing);
        for p in controllers {
            let run = Run::afterwards(Scope::new(Object::RULES, p), ONWARD.clone());
            self.frames.push(Frame::Run(Box::new(run)));
        }
        if !gone.iter().any(|(o, _)| self.chars(*o).is(CardType::Plane)) {
            return vec![];
        }
        let planeswalking = |o: &&ObjId| match &self.obj(**o).kind {
            ObjKind::Ability(a) => {
                let walks = |e: &Effect| matches!(e, Effect::Act { act: Act::Planeswalk, .. });
                a.source == Object::RULES && a.body.effects.iter().any(walks)
            }
            _ => false,
        };
        let all = self.stack.iter().filter(planeswalking);
        all.map(|o| Event::Cease { obj: *o }).collect()
    }

    // ---- Exceptions ----

    /// A plane or phenomenon reaches everybody, unless several players have turns at the same time.
    /// [CR 801.18, 901.13]
    pub(crate) fn reaches_all(&self, source: ObjId) -> bool {
        !self.config.turn_markers && self.is_planar(source)
    }
    pub(crate) fn reaches_plane(&self, p: PlayerId, plane: ObjId) -> bool {
        self.reaches_all(plane) || self.in_range(p, plane.into())
    }
    /// Who "you" is: of a face-up plane or phenomenon, everybody who shares the turn.
    /// [CR 901.12c]
    pub(crate) fn you(&self, s: &Scope) -> Vec<PlayerId> {
        if !self.config.shared_turns || !self.is_planar(s.source) {
            return vec![s.you];
        }
        self.players_from(s.you).filter(|p| self.same_side(s.you, *p)).collect()
    }
}

impl Config {
    /// Only Planechase games, of any number of players, have planar decks.
    /// [CR 311.1, 312.1, 901.2, 901.3, 901.15a]
    pub(crate) fn check_planes(&self, decks: &[crate::Deck], begins: bool) -> Result<(), String> {
        let any = |d: &crate::Deck| !d.planes.is_empty();
        let has_plane =
            |d: &crate::Deck| d.planes.iter().any(|c| c.types.contains(CardType::Plane));
        let is_planar = |c: &crate::card::CardDef| {
            c.types.contains(CardType::Plane) || c.types.contains(CardType::Phenomenon)
        };
        if let Some(c) = decks.iter().flat_map(|d| &d.planes).find(|c| !is_planar(c)) {
            return Err(format!("{} can't be in a planar deck", c.name));
        }
        match self.planechase {
            None if decks.iter().any(any) => {
                Err("there are planar decks only in Planechase games".into())
            }
            // Or it would never end. [CR 103.7]
            Some(PlanarDecks::Each) if begins && !decks.iter().all(has_plane) => {
                Err("each player needs a planar deck with a plane in it".into())
            }
            Some(PlanarDecks::One) if begins && !decks.iter().any(has_plane) => {
                Err("the planar deck needs a plane".into())
            }
            _ => Ok(()),
        }
    }
}
