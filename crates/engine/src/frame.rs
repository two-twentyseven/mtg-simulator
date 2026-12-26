//! Work in progress, as data. `Game::step` advances the top frame; frames push
//! others above themselves and are stepped again when those are finished.

use crate::{
    announce::{Announce, ManaAbility, Pay, What},
    card::{Ability, Cant, Keyword},
    combat::{CombatDamage, Declare},
    commanders::CommanderGame,
    decision::{Choice, Kind, Reason},
    ending::Ending,
    eval::{Paying, Scope},
    event::{DestroyedBy, Event, EventsFrame, Move, MoveCause, simple_move},
    kinds::Has,
    replace::{Aftermath, Applied},
    resolve::{Run, SpecialDoes},
    state::*,
    teams::TeamOrder,
    types::{CardType, CounterKind, Entity, ObjId, POISON, PlayerId, Sector, Supertype},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub enum Frame {
    Setup(Setup),
    Mulligan(Mulligan),
    Opening(Opening),
    /// Draw this many cards.
    DrawCards {
        player: PlayerId,
        count: u32,
    },
    /// How many has been settled.
    Drawing,
    /// Draw this many cards, one at a time. [CR 121.2]
    Draws {
        player: PlayerId,
        left: u32,
    },
    /// Runs the rest of the turn, then the next, and so on.
    Turn,
    Step(StepStage),
    /// A phase was about to begin; its number.
    Phase(u32),
    Priority(Priority),
    /// The turn or the combat phase is ended by an effect. [CR 725.1, 725.2]
    Ending(Ending),
    /// Triggered abilities up to this one are being put on the stack. Any that
    /// trigger meanwhile wait. [CR 603.3b]
    Triggers(ObjId),
    Announce(Box<Announce>),
    Pay(Box<Pay>),
    ManaAbility(ManaAbility),
    Run(Box<Run>),
    /// The active player chooses who will be attacked. [CR 507.1]
    Defender,
    Attack(Declare<Entity>),
    /// The blocks of this player. [CR 802.4]
    Block(PlayerId, Declare<ObjId>),
    CombatDamage(CombatDamage),
    Events(EventsFrame),
    Untap(UntapFrame),
    /// Below what happens instead of something: these effects have been applied to it.
    /// [CR 614.5]
    Instead(Vec<Applied>),
    /// What replacement and prevention effects do directly after some events. [CR 615.5]
    Aftermath(Vec<Aftermath>),
    /// Makes these the events most recently committed again.
    Committed(Vec<Event>),
    /// Commanders that would go from a subgame to a library. [CR 903.9b]
    HomeFromSubgame(Vec<ObjId>),
    /// Players who each draw this many cards.
    TeamDraws(Vec<(PlayerId, u32)>),
    /// Whether each of these cards is revealed as it is drawn, last first. [CR 121.9]
    AsDrawn(Vec<ObjId>),
    /// A player with priority plays this card as a land.
    Land {
        player: PlayerId,
        card: ObjId,
        side: u8,
    },
}

#[derive(Clone, Copy, Hash, Debug, Serialize, Deserialize)]
pub enum Setup {
    /// Settle who goes first.
    Start,
    /// This player chooses who goes first.
    Choose(PlayerId),
    /// Of the nth player, counted from the one who starts.
    Companions(usize),
    /// They put conspiracies into the command zone, or secretly choose names for them.
    /// [CR 315.2, 702.106a]
    Conspiracies(usize),
    Agendas(PlayerId),
    /// The nth player may exile cards from outside the game for the next such card of their deck,
    /// from this place on, and which ones for the card that is there. [CR 607.2n]
    SetAside(usize, usize),
    Exile(usize, usize),
    Shuffle,
    /// [CR 407.2]
    Ante,
    Draw,
    Mulligan,
    Opening,
    /// The nth of the players who begin with a plane turns up the top card of their planar deck, and
    /// again if it is a phenomenon. [CR 103.7]
    Planes(usize),
    StartingPlane(usize),
    Begin,
}

/// Players taking actions with cards from their opening hands. [CR 103.6]
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Opening {
    left: Vec<PlayerId>,
    /// The first of them has been chosen among their team, if that was necessary.
    #[serde(default)]
    going: bool,
    /// What has been done with which cards.
    done: Vec<(ObjId, usize)>,
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Mulligan {
    /// Players who have not kept, still to declare this round.
    undeclared: Vec<PlayerId>,
    /// Players taking a mulligan this round.
    taking: Vec<PlayerId>,
    /// The next of them has declined to do anything else first. [CR 103.5b]
    ready: bool,
    /// Which of a team declares next.
    order: TeamOrder,
    stage: MulliganStage,
}

#[derive(Clone, Copy, Hash, Debug, Serialize, Deserialize)]
enum MulliganStage {
    Declare,
    Shuffle,
    Draw,
    /// How many of `taking` have put cards on the bottom.
    Bottom(usize),
}

#[derive(Clone, Copy, Hash, Debug, Serialize, Deserialize)]
pub enum StepStage {
    /// It was about to begin.
    Begins,
    /// Turn-based actions. [CR 703.3, 703.1, 703.2]
    Actions,
    Priority,
    End,
    /// These players of the active team have discarded, and perhaps one has been asked to.
    CleanupDiscard {
        done: PlayerSet,
        next: Option<PlayerId>,
        order: TeamOrder,
    },
    CleanupDamage,
    /// [CR 514.3a]
    CleanupCheck,
}

/// A choice that has to be made before state-based actions can be performed: which
/// legendary permanent to keep, or who will protect a battle.
struct Unsettled {
    player: PlayerId,
    about: About,
    from: Vec<Entity>,
}
#[derive(Clone, Copy)]
enum About {
    Legends,
    Protector(ObjId),
    /// Those that may go to the command zone. [CR 903.9a]
    Commanders,
}

/// Determining what untaps. [CR 502.3]
#[derive(Clone, Hash, Debug, Default, Serialize, Deserialize)]
pub struct UntapFrame {
    /// Phasing comes first, and not at all without this step. [CR 502.1, 702.26m]
    phased: bool,
    /// Then it can become day or night. [CR 502.2, 703.4b]
    checked: bool,
    /// What the player leaves tapped.
    staying: Option<Vec<Entity>>,
    /// Picked so far, of those that can't all untap.
    chosen: Vec<ObjId>,
    /// How many players of the active team are done, and what they untap. [CR 805.4]
    done: usize,
    ready: Vec<ObjId>,
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Priority {
    pub(crate) holder: PlayerId,
    /// Who has passed since anybody has done something. [CR 117.4, 405.5]
    pub(crate) passed: PlayerSet,
    pub(crate) ask: bool,
    /// Another turn that goes on at the same time comes first. [CR 807.4]
    yields: bool,
    /// State-based actions only: nobody gets priority afterwards. [CR 725.1c, 725.2c]
    only_check: bool,
    /// Chosen to stay under the "legend rule". [CR 704.5j]
    kept: Vec<ObjId>,
    /// New protectors of battles that have been chosen. [CR 704.5x, 704.5y]
    protect: Vec<(ObjId, PlayerId)>,
    /// Players who have chosen which of their commanders go to the command zone. [CR 903.9a]
    returning: Vec<(PlayerId, Vec<ObjId>)>,
    /// The sectors chosen for creatures. [CR 704.5u]
    sectors: Vec<(ObjId, Sector)>,
}

impl Priority {
    fn new(holder: PlayerId) -> Self {
        Priority {
            holder,
            passed: PlayerSet::NONE,
            ask: false,
            yields: false,
            only_check: false,
            kept: vec![],
            returning: vec![],
            protect: vec![],
            sectors: vec![],
        }
    }
}

impl Game {
    /// Whether a spell or ability is being cast or activated.
    pub(crate) fn is_announcing(&self) -> bool {
        self.frames.iter().any(|f| matches!(f, Frame::Announce(_) | Frame::ManaAbility(_)))
    }
    /// Advance the top frame.
    pub(crate) fn step(&mut self) {
        self.settle_stand_in();
        if self.see_off() {
            return;
        }
        // [CR 121.8, 601.2i]
        if !self.unseen.is_empty() && !self.is_announcing() {
            let unseen = std::mem::take(&mut self.unseen);
            let there = |o: &ObjId| self.present(*o).is_some();
            let cards = unseen.into_iter().filter(there).collect();
            return self.propose(vec![Event::SeeDrawn { cards }]);
        }
        // Once they are seen, if they were drawn during that. [CR 121.8, 121.9]
        let hidden = |o: &ObjId| self.present(*o).is_some_and(|o| o.face_down.is_some());
        if !self.first_drawn.is_empty()
            && !self.is_announcing()
            && !self.first_drawn.iter().any(hidden)
        {
            let cards = std::mem::take(&mut self.first_drawn);
            let can = |o: &ObjId| self.present(*o).is_some() && self.is_revealed_as_drawn(*o);
            let may: Vec<_> = cards.iter().copied().filter(can).collect();
            let shown = self.reveal_first_drawn(&cards);
            if !may.is_empty() || !shown.is_empty() {
                self.frames.push(Frame::Committed(self.committed.clone()));
                self.frames.push(Frame::AsDrawn(may));
                if !shown.is_empty() {
                    let cards = shown;
                    return self.propose(vec![Event::Reveal { cards, to: PlayerSet::ALL }]);
                }
            }
        }
        match self.frames.pop().expect("a game always has work left") {
            Frame::Setup(s) => self.step_setup(s),
            Frame::Mulligan(f) => self.step_mulligan(f),
            Frame::Opening(f) => self.step_opening(f),
            Frame::Defender => self.step_defender(),
            Frame::TeamDraws(left) => self.step_team_draws(left),
            Frame::HomeFromSubgame(left) => self.step_home_from_subgame(left),
            // Effects can change how many there are, before any single draw. [CR 121.2a]
            Frame::DrawCards { player, count } => {
                if self.may_change_draws() {
                    self.frames.push(Frame::Drawing);
                    self.propose(vec![Event::DrawCards { player, count }]);
                } else {
                    self.frames.push(Frame::Draws { player, left: count });
                }
            }
            Frame::Drawing => {
                for e in &self.committed {
                    if let Event::DrawCards { player, count } = e {
                        self.frames.push(Frame::Draws { player: *player, left: *count });
                    }
                }
            }
            Frame::Draws { player, left } => {
                if left > 0 {
                    self.frames.push(Frame::Draws { player, left: left - 1 });
                    self.propose(vec![Event::Draw { player }]);
                }
            }
            Frame::Turn => self.step_turn(),
            // [CR 500.11, 614.10, 614.10a]
            Frame::Phase(n) => {
                if self.turn.entered != Some(n) {
                    self.turn.queue.retain(|s| s.phase != n);
                }
            }
            Frame::Step(s) => self.step_step(s),
            Frame::Ending(e) => self.step_ending(e),
            Frame::Priority(f) => self.step_priority(f),
            Frame::Triggers(last) => self.step_triggers(last),
            Frame::Announce(f) => self.step_announce(f),
            Frame::Pay(f) => self.step_pay(f),
            Frame::ManaAbility(f) => self.step_mana_ability(f),
            Frame::Run(f) => self.step_run(f),
            Frame::Attack(f) => self.step_attack(f),
            Frame::Block(player, f) => self.step_block(player, f),
            Frame::CombatDamage(f) => self.step_combat_damage(f),
            Frame::Events(f) => self.step_events(f),
            Frame::Untap(f) => self.step_untap(f),
            Frame::Instead(_) => {}
            Frame::Aftermath(left) => self.step_aftermath(left),
            Frame::Committed(events) => self.committed = events,
            Frame::AsDrawn(cards) => self.step_as_drawn(cards),
            Frame::Land { player, card, side } => self.step_land(player, card, side),
        }
    }

    fn is_revealed_as_drawn(&self, card: ObjId) -> bool {
        self.chars(card).abilities.iter().any(|a| matches!(a, Ability::MayRevealAsDrawn(_)))
    }
    /// Those that something says are revealed. "Whenever you reveal a card this way" triggers, for
    /// each of the abilities that say so.
    // [CR 603.11, 607.2h]
    fn reveal_first_drawn(&mut self, cards: &[ObjId]) -> Vec<ObjId> {
        let (mut shown, mut now) = (vec![], vec![]);
        for &card in cards.iter().filter(|o| self.present(**o).is_some()) {
            let owner = self.obj(card).owner;
            for w in self.working(&[Has::RevealsFirstDrawn]).filter(|w| w.you == owner) {
                let Ability::RevealsFirstDrawn { what, body } = w.ability else { continue };
                if !shown.contains(&card) {
                    shown.push(card);
                }
                if self.has_qualities(card.into(), what, &w.scope()) {
                    let ability = StackAbility::new(w.source, body.clone(), None, Some(w.this));
                    let cause = Cause { objects: vec![card], ..Cause::default() };
                    now.push(Pending::new(owner, ability, cause));
                }
            }
        }
        for p in now {
            let id = self.new_id();
            self.triggered.push(Pending { id, ..p });
        }
        shown
    }
    /// Each of these may be revealed. "When you reveal this card this way" triggers then.
    // [CR 121.9, 702.94a, 702.94b]
    fn step_as_drawn(&mut self, mut cards: Vec<ObjId>) {
        let Some(&card) = cards.last() else { return };
        let owner = self.obj(card).owner;
        let Some(yes) = self.take_yes() else {
            self.frames.push(Frame::AsDrawn(cards));
            return self.ask_about(owner, Reason::RevealDrawn, Kind::YesNo, Some(card));
        };
        cards.pop();
        self.frames.push(Frame::AsDrawn(cards));
        if !yes {
            return;
        }
        let chars = self.chars_arc(card);
        for (index, a) in chars.abilities.iter().enumerate() {
            let Ability::MayRevealAsDrawn(body) = a else { continue };
            let which = chars.ability_id(index);
            let ability = StackAbility::new(card, body.clone(), None, Some(which));
            let cause = Cause { objects: vec![card], ..Cause::default() };
            let now = Pending::new(owner, ability, cause);
            let id = self.new_id();
            self.triggered.push(Pending { id, ..now });
        }
        self.propose(vec![Event::Reveal { cards: vec![card], to: PlayerSet::ALL }]);
    }

    // ---- Starting the game ----

    // [CR 103.1, 103.3, 103.5, 103.8, 101.4e]
    fn step_setup(&mut self, s: Setup) {
        let next = |g: &mut Game, s| g.frames.push(Frame::Setup(s));
        match s {
            Setup::Start => {
                // [CR 103.1b, 904.6]
                if let Some(p) = self.config.only_archenemy() {
                    self.turn.active = p;
                    return next(self, Setup::Companions(0));
                }
                let chooser = match self.config.first {
                    First::Player(p) => {
                        self.turn.active = self.primary(p);
                        return next(self, Setup::Companions(0));
                    }
                    First::Chooser(p) => self.primary(p),
                    // The middle of a random team, if teams sit together. [CR 808.4, 809.4]
                    First::RandomChooser
                        if !self.config.shared_turns && !self.config.middles().is_empty() =>
                    {
                        let middles = self.config.middles();
                        self.turn.active = middles[self.rng.below(middles.len())];
                        return next(self, Setup::Companions(0));
                    }
                    First::RandomChooser => {
                        let any = PlayerId(self.rng.below(self.players.len()) as u8);
                        self.primary(any)
                    }
                };
                next(self, Setup::Choose(chooser));
            }
            // A team begins if teams share their turns. [CR 103.1a, 805.3]
            Setup::Choose(chooser) => {
                let players = self.players_from(chooser);
                let players: Vec<_> = players.filter(|p| self.primary(*p) == *p).collect();
                if let Some(i) = self.take_choice() {
                    self.turn.active = players[i];
                    return next(self, Setup::Companions(0));
                }
                next(self, Setup::Choose(chooser));
                let options = players.into_iter().map(Choice::Player).collect();
                let kind = Kind::Choose { options, reverses: None };
                self.ask(chooser, Reason::StartingPlayer, kind);
            }
            // [CR 103.2b, 702.139a]
            Setup::Companions(i) => {
                let Some(p) = self.setup_seat(i) else {
                    // After the starting decks have been looked at. [CR 103.2c, 702.139b]
                    next(self, Setup::Conspiracies(0));
                    return self.propose(self.set_out());
                };
                let from = self.companions(p);
                if from.is_empty() {
                    return next(self, Setup::Companions(i + 1));
                }
                if let Some(chosen) = self.take_objects() {
                    next(self, Setup::Companions(i + 1));
                    let event = |card: &ObjId| Event::Companion { player: p, card: *card };
                    return self.propose(chosen.iter().map(event).collect());
                }
                next(self, Setup::Companions(i));
                let from = from.into_iter().map(Entity::Object).collect();
                let kind = Kind::Select { from, min: 0, max: 1, ordered: false };
                self.ask(p, Reason::Companion, kind);
            }
            // [CR 103.2, 103.2e, 315.2, 905.4]
            Setup::Conspiracies(i) => {
                let Some(p) = self.setup_seat(i) else {
                    self.turn.active = self.makes_itself_start().unwrap_or(self.turn.active);
                    return next(self, Setup::SetAside(0, 0));
                };
                let from = self.conspiracies(p);
                if from.is_empty() {
                    next(self, Setup::Conspiracies(i + 1));
                    // Those that are there already as a game restarts need names too.
                    return next(self, Setup::Agendas(p));
                }
                if let Some(chosen) = self.take_objects() {
                    next(self, Setup::Conspiracies(i + 1));
                    next(self, Setup::Agendas(p));
                    return self.propose(self.conspire(&chosen));
                }
                next(self, Setup::Conspiracies(i));
                let max = from.len();
                let from = from.into_iter().map(Entity::Object).collect();
                let kind = Kind::Select { from, min: 0, max, ordered: false };
                self.ask(p, Reason::Conspiracies, kind);
            }
            Setup::Agendas(p) => self.name_agendas(p),
            // [CR 607.2n]
            Setup::SetAside(i, from) => {
                let Some(p) = self.setup_seat(i) else { return next(self, Setup::Shuffle) };
                let Some((at, min, _, those)) = self.sets_aside(p, from) else {
                    return next(self, Setup::SetAside(i + 1, 0));
                };
                if those.len() < min {
                    return next(self, Setup::SetAside(i, at + 1));
                }
                let card = self.player(p).library[at];
                if let Some(yes) = self.take_yes() {
                    if !yes {
                        return next(self, Setup::SetAside(i, at + 1));
                    }
                    next(self, Setup::Exile(i, at));
                    let cards = vec![card];
                    return self.propose(vec![Event::Reveal { cards, to: PlayerSet::ALL }]);
                }
                // They know their deck, whose order means nothing yet.
                self.show(&[card], PlayerSet::one(p));
                next(self, Setup::SetAside(i, at));
                self.ask_about(p, Reason::RevealFromDeck, Kind::YesNo, Some(card));
            }
            Setup::Exile(i, at) => {
                let found = self.setup_seat(i).and_then(|p| Some((p, self.sets_aside(p, at)?)));
                // Unless they have left meanwhile.
                let Some((p, (_, min, max, from))) = found else {
                    return next(self, Setup::SetAside(i + 1, 0));
                };
                let card = self.player(p).library[at];
                if let Some(chosen) = self.take_objects() {
                    next(self, Setup::SetAside(i, at + 1));
                    return self.propose(self.set_aside(p, card, &chosen));
                }
                next(self, Setup::Exile(i, at));
                let kind = Kind::Select { from, min, max, ordered: false };
                self.ask_about(p, Reason::SetAside, kind, Some(card));
            }
            Setup::Shuffle => {
                self.turn.starting = self.turn.active;
                next(self, Setup::Ante);
                self.propose(self.shuffle_all());
            }
            Setup::Ante => {
                next(self, Setup::Draw);
                let events = self.play_for_ante();
                self.propose(events);
            }
            Setup::Draw => {
                next(self, Setup::Mulligan);
                self.draw_opening_hands(self.apnap().collect());
            }
            // Each team in turn order. [CR 103.5d, 805.3a]
            Setup::Mulligan => {
                next(self, Setup::Opening);
                let undeclared = self.apnap().collect();
                let stage = MulliganStage::Declare;
                self.frames.push(Frame::Mulligan(Mulligan {
                    undeclared,
                    taking: vec![],
                    ready: false,
                    order: TeamOrder::Open,
                    stage,
                }));
            }
            // [CR 103.6c, 805.3b]
            Setup::Opening => {
                next(self, Setup::Planes(0));
                let left = self.apnap().collect();
                self.frames.push(Frame::Opening(Opening { left, going: false, done: vec![] }));
            }
            // [CR 901.5]
            Setup::Planes(n) => {
                if !self.turn_up_starting_plane(n) {
                    next(self, Setup::Begin);
                }
            }
            Setup::StartingPlane(n) => self.check_starting_plane(n),
            // It is there already if the effect that restarted the game comes first. [CR 728.4]
            Setup::Begin => {
                if !self.frames.iter().any(|f| matches!(f, Frame::Turn)) {
                    self.frames.push(Frame::Turn);
                }
            }
        }
    }

    /// Each player in turn takes all of these actions they like, in any order.
    // [CR 103.6, 103.6a, 103.6b, 101.4e]
    fn step_opening(&mut self, mut f: Opening) {
        // Teammates in the order they like. [CR 103.6c]
        if !f.going {
            f.left.retain(|p| !self.could_open(*p, &f.done).is_empty());
            let i = match self.who_goes_first(&f.left) {
                Ok(i) => i,
                Err((asked, options)) => {
                    self.frames.push(Frame::Opening(f));
                    return self.ask_team(asked, options);
                }
            };
            if f.left.is_empty() {
                return;
            }
            f.left[..=i].rotate_right(1);
            f.going = true;
        }
        let Some(&p) = f.left.first() else { return };
        let mut options = self.could_open(p, &f.done);
        if options.is_empty() {
            f.left.remove(0);
            f.going = false;
            return self.frames.push(Frame::Opening(f));
        }
        options.push(Choice::Done);
        match self.take_choice().map(|i| options[i]) {
            Some(Choice::OpeningHand { obj, ability }) => {
                f.done.push((obj, ability));
                self.frames.push(Frame::Opening(f));
                if let Ability::OpeningHand(body) = &self.chars(obj).abilities[ability] {
                    let run = Run::unstacked(Scope::new(obj, p), body.clone());
                    self.frames.push(Frame::Run(Box::new(run)));
                }
            }
            Some(_) => {
                f.left.remove(0);
                f.going = false;
                self.frames.push(Frame::Opening(f));
            }
            None => {
                self.frames.push(Frame::Opening(f));
                self.ask(p, Reason::OpeningHand, Kind::Choose { options, reverses: None });
            }
        }
    }

    /// What they may still do with the cards in their opening hand.
    fn could_open(&self, p: PlayerId, done: &[(ObjId, usize)]) -> Vec<Choice> {
        let mut out = vec![];
        for &obj in &self.player(p).hand {
            for (_, ability, a) in self.abilities_of(obj) {
                if matches!(a, Ability::OpeningHand(_)) && !done.contains(&(obj, ability)) {
                    out.push(Choice::OpeningHand { obj, ability });
                }
            }
        }
        out
    }
    /// Which of these players, who are in turn order, does something first. If there are several of
    /// the first one's team, the team chooses.
    pub(crate) fn who_goes_first(
        &mut self,
        left: &[PlayerId],
    ) -> Result<usize, (PlayerId, Vec<Choice>)> {
        let Some(first) = left.first() else { return Ok(0) };
        let team: Vec<_> = (0..left.len()).filter(|i| self.same_side(*first, left[*i])).collect();
        match self.take_choice() {
            Some(i) => Ok(team[i]),
            None if team.len() > 1 => {
                let options = team.iter().map(|i| Choice::Player(left[*i])).collect();
                Err((self.primary(*first), options))
            }
            None => Ok(0),
        }
    }
    /// These players draw this many cards, one player after another. A team chooses who of them
    /// goes first if there is an effect that lets the players choose something as they draw.
    /// [CR 121.2c, 121.2d]
    fn step_team_draws(&mut self, mut left: Vec<(PlayerId, u32)>) {
        if left.is_empty() {
            return;
        }
        let who: Vec<_> = left.iter().map(|d| d.0).collect();
        let first = if self.may_replace_draws() { self.who_goes_first(&who) } else { Ok(0) };
        match first {
            Ok(i) => {
                let (player, count) = left.remove(i);
                self.frames.push(Frame::TeamDraws(left));
                self.frames.push(Frame::DrawCards { player, count });
            }
            Err((asked, options)) => {
                self.frames.push(Frame::TeamDraws(left));
                self.ask_team(asked, options);
            }
        }
    }

    /// [CR 402.1]
    fn draw_opening_hands(&mut self, players: Vec<PlayerId>) {
        for player in players.into_iter().rev() {
            self.frames.push(Frame::Draws { player, left: self.starting_hand(player) });
        }
    }

    /// Cards to put on the bottom after this many mulligans. [CR 103.5, 103.5c, 800.6, 903.12g]
    fn mulligan_penalty(&self, mulligans: u32) -> u32 {
        let free = self.players.len() > 2 || self.config.commander == Some(CommanderGame::Brawl);
        mulligans.saturating_sub(free.into())
    }

    /// What they may do before they say whether they take a mulligan. [CR 103.5b]
    fn could_mulligan(&self, p: PlayerId) -> Vec<Choice> {
        let mut out = vec![];
        for &obj in &self.player(p).hand {
            let all = self.abilities_of(obj);
            let these = all.filter(|(_, _, a)| matches!(a, Ability::CouldMulligan(_)));
            out.extend(these.map(|(_, ability, _)| Choice::OpeningHand { obj, ability }));
        }
        out
    }

    // [CR 103.5, 103.5c]
    fn step_mulligan(&mut self, mut f: Mulligan) {
        match f.stage {
            MulliganStage::Declare => {
                if f.ready
                    && let Some(yes) = self.take_yes()
                {
                    let p = f.undeclared.remove(0);
                    (f.ready, f.order) = (false, TeamOrder::Open);
                    if yes {
                        f.taking.push(p);
                    }
                }
                let asked = f.undeclared.first().copied();
                // Not once the opening hand would be zero cards.
                f.undeclared.retain(|p| {
                    self.is_playing(*p)
                        && self.mulligan_penalty(self.player(*p).mulligans) < self.starting_hand(*p)
                });
                if f.undeclared.first() != asked.as_ref() {
                    // Whoever has left leaves the question to the next one.
                    (f.ready, f.order) = (false, TeamOrder::Open);
                }
                // [CR 805.3a]
                if let Err((asked, options)) =
                    self.settle_first(&mut f.undeclared, &mut f.order, |_, _| true)
                {
                    self.frames.push(Frame::Mulligan(f));
                    return self.ask_team(asked, options);
                }
                if let Some(&p) = f.undeclared.first() {
                    let could = if f.ready { vec![] } else { self.could_mulligan(p) };
                    let could = could.into_iter().chain([Choice::Done]).collect::<Vec<_>>();
                    let chosen = self.take_choice().map(|i| could[i]);
                    f.ready |= chosen == Some(Choice::Done);
                    let asks = !f.ready && could.len() > 1;
                    f.ready = !asks;
                    self.frames.push(Frame::Mulligan(f));
                    if let Some(Choice::OpeningHand { obj, ability }) = chosen {
                        if let Ability::CouldMulligan(body) = &self.chars(obj).abilities[ability] {
                            let run = Run::unstacked(Scope::new(obj, p), body.clone());
                            self.frames.push(Frame::Run(Box::new(run)));
                        }
                        return;
                    }
                    if asks {
                        let kind = Kind::Choose { options: could, reverses: None };
                        return self.ask(p, Reason::CouldMulligan, kind);
                    }
                    return self.ask(p, Reason::Mulligan, Kind::YesNo);
                }
                if f.taking.is_empty() {
                    return; // Everyone has kept.
                }
                let mut moves = vec![];
                for p in &f.taking {
                    self.players[p.index()].mulligans += 1;
                    let hand = &self.players[p.index()].hand;
                    let back = |o: &ObjId| simple_move(*o, Zone::Library, MoveCause::Mulligan);
                    moves.extend(hand.iter().map(back));
                }
                f.stage = MulliganStage::Shuffle;
                self.frames.push(Frame::Mulligan(f));
                self.propose(moves);
            }
            MulliganStage::Shuffle => {
                let all = f
                    .taking
                    .iter()
                    .map(|p| Event::Shuffle { player: *p, except: vec![], under: vec![] })
                    .collect();
                f.stage = MulliganStage::Draw;
                self.frames.push(Frame::Mulligan(f));
                self.propose(all);
            }
            MulliganStage::Draw => {
                let taking = f.taking.clone();
                f.stage = MulliganStage::Bottom(0);
                self.frames.push(Frame::Mulligan(f));
                self.draw_opening_hands(taking);
            }
            MulliganStage::Bottom(i) => {
                let Some(&player) = f.taking.get(i) else {
                    let undeclared = std::mem::take(&mut f.taking);
                    let stage = MulliganStage::Declare;
                    return self.frames.push(Frame::Mulligan(Mulligan {
                        undeclared,
                        taking: vec![],
                        ready: false,
                        order: TeamOrder::Open,
                        stage,
                    }));
                };
                if self.mulligan_penalty(self.player(player).mulligans) == 0 {
                    f.stage = MulliganStage::Bottom(i + 1);
                    self.frames.push(Frame::Mulligan(f));
                } else if let Some(cards) = self.take_objects() {
                    f.stage = MulliganStage::Bottom(i + 1);
                    self.frames.push(Frame::Mulligan(f));
                    let bottom = |obj| {
                        let m = Move::new(obj, Zone::Library, MoveCause::Mulligan);
                        Event::Move(Move { bottom: true, ..m })
                    };
                    self.propose(cards.into_iter().map(bottom).collect());
                } else {
                    self.frames.push(Frame::Mulligan(f));
                    let p = self.player(player);
                    let n = self.mulligan_penalty(p.mulligans).min(p.hand.len() as u32) as usize;
                    let from = p.hand.iter().map(|o| Entity::Object(*o)).collect();
                    let kind = Kind::Select { from, min: n, max: n, ordered: true };
                    self.ask(player, Reason::MulliganBottom, kind);
                }
            }
        }
    }

    // ---- Turns and steps ----

    // [CR 500.1, 500.2, 500.3, 500.7, 500.12, 505.1, 505.2, 103.8a]
    fn step_turn(&mut self) {
        self.frames.push(Frame::Turn);
        if self.config.turn_markers && self.markers.is_empty() {
            self.hand_out_markers();
        }
        if let Some(&Planned { step, phase }) = self.turn.queue.front() {
            if self.turn.entered != Some(phase) {
                self.frames.push(Frame::Phase(phase));
                return self.propose(vec![Event::PhaseBegins { phase, kind: step.kind() }]);
            }
            self.turn.queue.pop_front();
            self.frames.push(Frame::Step(StepStage::Begins));
            return self.propose(vec![Event::StepBegins { step, phase }]);
        }
        if self.config.turn_markers {
            return self.step_marker();
        }
        let first = self.turn.number == 0;
        // [CR 500.7]
        let extra = self.turn.extra.pop();
        // Even if it is then skipped, that was this player's turn. [CR 614.10]
        let ExtraTurn { player, skips } = extra.unwrap_or_else(|| {
            if first {
                self.turn.regular = self.turn.active;
            } else {
                self.turn.regular = self.next_regular();
            }
            ExtraTurn { player: self.turn.regular, skips: vec![] }
        });
        // It is the turn of the whole team if it shares its turns. [CR 805.4, 805.8]
        let player = self.primary(player);
        // [CR 800.4k]
        if !self.is_playing(player) {
            if first {
                self.turn.active = self.next_player(player);
            }
            return self.turn_passes(player);
        }
        self.propose(vec![Event::TurnBegins { player, skips }]);
    }

    /// The active player determines what untaps, as far as there is a choice: first what
    /// they leave tapped, then one permanent after another where only some can untap. All
    /// of them untap at the same time. [CR 502.3, 703.4c]
    fn step_untap(&mut self, mut f: UntapFrame) {
        if !std::mem::replace(&mut f.phased, true) {
            let events = self.untap_step_phasing();
            if !events.is_empty() {
                self.frames.push(Frame::Untap(f));
                return self.propose(events);
            }
        }
        if !std::mem::replace(&mut f.checked, true)
            && let Some(event) = self.check_time()
        {
            self.frames.push(Frame::Untap(f));
            return self.propose(vec![event]);
        }
        let team = self.active_players();
        let Some(&active) = team.get(f.done) else {
            let events = f.ready.into_iter().map(|obj| Event::Untap { obj }).collect();
            return self.propose(events);
        };
        let cants = self.cants();
        let mut all: Vec<_> = self.controlled_by(active).filter(|o| self.obj(*o).tapped).collect();
        all.retain(|o| {
            !cants.iter().any(|(s, c)| {
                matches!(c, Cant::UntapInStep(what) if self.has_qualities((*o).into(), what, s))
            })
        });
        // Some of these, of which only so many can untap.
        let limits: Vec<(Vec<ObjId>, usize)> = cants
            .iter()
            .filter_map(|(s, c)| match c {
                Cant::UntapMoreThan { n, what } => {
                    let fits = |o: &&ObjId| self.has_qualities((**o).into(), what, s);
                    Some((all.iter().filter(fits).copied().collect(), *n as usize))
                }
                _ => None,
            })
            .collect();
        let optional: Vec<Entity> = all
            .iter()
            .filter(|o| {
                self.working(&[Has::MayStayTapped]).any(|w| {
                    matches!(w.ability, Ability::MayStayTapped(what)
                        if w.you == active && self.has_qualities((**o).into(), what, &w.scope()))
                })
            })
            .map(|o| (*o).into())
            .collect();
        if f.staying.is_none() {
            if optional.is_empty() {
                f.staying = Some(vec![]);
            } else if let Some(v) = self.take_entities() {
                f.staying = Some(v);
            } else {
                self.frames.push(Frame::Untap(f));
                let max = optional.len();
                let kind = Kind::Select { from: optional, min: 0, max, ordered: false };
                return self.ask(active, Reason::StayTapped, kind);
            }
        }
        if let Some(v) = self.take_entities() {
            f.chosen.extend(v.into_iter().filter_map(Entity::object));
        }
        let staying = f.staying.as_ref().unwrap();
        all.retain(|o| !staying.contains(&(*o).into()) && !f.chosen.contains(o));
        let fits = |more: &[ObjId]| {
            limits
                .iter()
                .all(|(of, n)| f.chosen.iter().chain(more).filter(|o| of.contains(o)).count() <= *n)
        };
        let limited = |o: &ObjId| limits.iter().any(|(of, _)| of.contains(o));
        let (some, free): (Vec<_>, Vec<_>) = all.into_iter().partition(limited);
        let left: Vec<_> = some.into_iter().filter(|o| fits(&[*o])).collect();
        if !fits(&left) {
            self.frames.push(Frame::Untap(f));
            let from = left.into_iter().map(Entity::Object).collect();
            let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
            return self.ask(active, Reason::Untap, kind);
        }
        f.ready.extend(free.into_iter().chain(left).chain(f.chosen.drain(..)));
        f.done += 1;
        f.staying = None;
        self.frames.push(Frame::Untap(f));
    }

    fn step_step(&mut self, stage: StepStage) {
        let team = self.active_players();
        let step = self.turn.step;
        match stage {
            // Nothing happens in a step that is skipped. [CR 500.11, 614.10, 614.10a]
            StepStage::Begins => {
                if self.committed.iter().any(|e| matches!(e, Event::StepBegins { .. })) {
                    self.frames.push(Frame::Step(StepStage::Actions));
                }
            }
            StepStage::Actions => {
                self.frames.push(Frame::Step(match step {
                    // Nobody gets priority. [CR 502.4, 514.3]
                    Step::Untap => StepStage::End,
                    Step::Cleanup => StepStage::CleanupDiscard {
                        done: PlayerSet::NONE,
                        next: None,
                        order: TeamOrder::Open,
                    },
                    _ => StepStage::Priority,
                }));
                match step {
                    // [CR 502.3]
                    Step::Untap => {
                        self.frames.push(Frame::Untap(UntapFrame::default()));
                    }
                    Step::PrecombatMain => {
                        // Then they roll. [CR 505.5, 703.4g, 718.4]
                        let visits = |p: &&PlayerId| self.controls_attractions(**p);
                        for &p in team.iter().rev().filter(visits).collect::<Vec<_>>() {
                            let scope = Scope::new(Object::RULES, p);
                            let roll = crate::token::act(
                                crate::actions::Act::RollToVisit,
                                crate::card::Ref::You,
                            );
                            let run = Run::afterwards(scope, [roll].into());
                            self.frames.push(Frame::Run(Box::new(run)));
                        }
                        let events: Vec<_> =
                            team.iter().flat_map(|p| self.lore_counters(*p)).collect();
                        if !events.is_empty() {
                            self.propose(events);
                        }
                        // Before all that. [CR 505.3, 703.4e, 904.9]
                        let villains = |p: &&PlayerId| self.config.archenemies.contains(p);
                        for &p in team.iter().rev().filter(villains).collect::<Vec<_>>() {
                            let scope = Scope::new(Object::RULES, p);
                            let act = crate::actions::Act::SetInMotion;
                            let set = crate::token::act(act, crate::card::Ref::This);
                            let run = Run::afterwards(scope, [set].into());
                            self.frames.push(Frame::Run(Box::new(run)));
                        }
                    }
                    // Then the active player gets priority. [CR 504.1, 504.2, 405.6, 405.6e, 703.4d]
                    // Each player of the active team draws. [CR 121.2d, 805.4b, 805.6a]
                    Step::Draw => {
                        let draws = team.iter().map(|p| (*p, 1)).collect();
                        self.frames.push(Frame::TeamDraws(draws));
                    }
                    // [CR 506.2a, 507.1]
                    Step::BeginCombat => self.frames.push(Frame::Defender),
                    Step::DeclareAttackers => self.frames.push(Frame::Attack(Declare::Choose)),
                    Step::DeclareBlockers => self.begin_blocks(),
                    Step::CombatDamage => self.begin_combat_damage(),
                    _ => {}
                }
            }
            // The active player gets priority, after what has triggered is on the stack.
            // [CR 500.6, 503.1, 503.1a, 505.6, 507.2, 508.2, 508.2b, 509.2, 509.2a, 510.3, 510.3a]
            // [CR 511.1, 513.1]
            StepStage::Priority => {
                self.frames.push(Frame::Step(StepStage::End));
                self.push_priority();
            }
            // [CR 500.5, 511.3, 703.4q]
            StepStage::End => {
                // Not those of a later phase. [CR 506.1, 508.8]
                if step == Step::DeclareAttackers && !self.turn.fought {
                    let phase = self.turn.phase;
                    self.turn.queue.retain(|s| {
                        s.phase != phase
                            || !matches!(s.step, Step::DeclareBlockers | Step::CombatDamage)
                    });
                }
                let mut events: Vec<_> = self
                    .apnap()
                    .filter(|p| self.player(*p).mana.iter().any(|m| m.wears_off(step)))
                    .map(|player| Event::EmptyMana { player, after: Some(step) })
                    .collect();
                if step == Step::EndCombat {
                    events.push(Event::CombatEnds);
                }
                if !events.is_empty() {
                    self.propose(events);
                }
            }
            // [CR 402.2, 514.1, 703.4n]
            StepStage::CleanupDiscard { done, next, mut order } => {
                let next = next.filter(|p| team.contains(p));
                let too_many = |g: &Game, p: PlayerId| {
                    let hand = g.player(p).hand.len();
                    g.hand_limit(p).map_or(0, |limit| hand.saturating_sub(limit))
                };
                let mut left = team.clone();
                left.retain(|p| !done.contains(*p) && (next == Some(*p) || too_many(self, *p) > 0));
                if let Some(p) = next {
                    left.retain(|q| *q == p);
                }
                // [CR 805.6]
                if let Err((asked, options)) = self.settle_first(&mut left, &mut order, |_, _| true)
                {
                    let again = StepStage::CleanupDiscard { done, next, order };
                    self.frames.push(Frame::Step(again));
                    return self.ask_team(asked, options);
                }
                let Some(&p) = left.first() else {
                    return self.frames.push(Frame::Step(StepStage::CleanupDamage));
                };
                let after = StepStage::CleanupDiscard {
                    done: done.and(p),
                    next: None,
                    order: TeamOrder::Open,
                };
                if let Some(cards) = self.take_objects() {
                    self.frames.push(Frame::Step(after));
                    let discard = |o| simple_move(o, Zone::Graveyard, MoveCause::Discard);
                    self.propose(cards.into_iter().map(discard).collect());
                } else {
                    let n = too_many(self, p);
                    let now = StepStage::CleanupDiscard { done, next: Some(p), order };
                    self.frames.push(Frame::Step(now));
                    let from = self.player(p).hand.iter().map(|o| Entity::Object(*o)).collect();
                    let kind = Kind::Select { from, min: n, max: n, ordered: false };
                    self.ask(p, Reason::HandSize, kind);
                }
            }
            // [CR 514.2, 703.4p]
            StepStage::CleanupDamage => {
                self.turn.acted = false;
                self.frames.push(Frame::Step(StepStage::CleanupCheck));
                self.propose(vec![Event::CleanupEffects]);
            }
            // [CR 514.3, 514.3a]
            StepStage::CleanupCheck => {
                let actions = self.state_based_actions(&Priority::new(self.turn.active));
                // Whether there are any depends on a choice, such as to leave a commander where it
                // is. [CR 704.3, 903.9a]
                let Ok(actions) = actions else {
                    self.frames.push(Frame::Step(StepStage::CleanupCheck));
                    return self.push_check(true);
                };
                self.frames.push(Frame::Step(StepStage::End));
                let due = std::mem::take(&mut self.turn.acted) || !actions.is_empty();
                // [CR 704.5u]
                let due = due || self.without_sector(&[]).is_some();
                let due = due || self.leaves_phenomenon().is_some();
                if due || !self.triggered.is_empty() {
                    self.turn.queue.push_front(Planned { step, phase: self.turn.phase });
                    self.push_priority();
                }
            }
        }
    }

    // ---- Priority ----

    /// After turn-based actions. [CR 117.2c, 117.3a]
    fn push_priority(&mut self) {
        self.push_check(false);
    }
    /// State-based actions, and then priority unless there is to be `only_check`.
    pub(crate) fn push_check(&mut self, only_check: bool) {
        // The next one if there is no active player. [CR 800.4j]
        let holder = self.first_with_say().unwrap_or(self.turn.active);
        let yields = !only_check && self.yields();
        self.frames.push(Frame::Priority(Priority { only_check, yields, ..Priority::new(holder) }));
    }

    // Spells and abilities resolve, and are announced, in frames above this one, so nobody
    // has priority then. The one that resolves is the last one added.
    // [CR 117.2e, 117.3d, 117.7]
    // [CR 117.3, 117.4, 117.5]
    fn step_priority(&mut self, mut f: Priority) {
        if !f.ask {
            // [CR 702.158c, 704.5u]
            if let Some((player, creature)) = self.without_sector(&f.sectors) {
                let Some(i) = self.take_choice() else {
                    self.frames.push(Frame::Priority(f));
                    let options = Sector::ALL.map(Choice::Sector).to_vec();
                    let kind = Kind::Choose { options, reverses: None };
                    return self.ask_about(player, Reason::AssignSector, kind, Some(creature));
                };
                f.sectors.push((creature, Sector::ALL[i]));
                return self.frames.push(Frame::Priority(f));
            }
            let mut events = self.state_based_actions(&f);
            // The answer is to the question that comes up again.
            if let (Err(q), Some(v)) = (&events, self.take_entities()) {
                match q.about {
                    About::Protector(battle) => {
                        f.protect.extend(v[0].player().map(|p| (battle, p)));
                    }
                    About::Legends => f.kept.extend(v[0].object()),
                    About::Commanders => {
                        f.returning
                            .push((q.player, v.into_iter().filter_map(Entity::object).collect()));
                    }
                }
                events = self.state_based_actions(&f);
            }
            let events = match events {
                Ok(v) => v,
                Err(Unsettled { player, about, from }) => {
                    self.frames.push(Frame::Priority(f));
                    let (reason, min, max, battle) = match about {
                        About::Legends => (Reason::LegendRule, 1, 1, None),
                        About::Protector(battle) => (Reason::Protector, 1, 1, Some(battle)),
                        About::Commanders => (Reason::CommandZone, 0, from.len(), None),
                    };
                    let kind = Kind::Select { from, min, max, ordered: false };
                    return self.ask_about(player, reason, kind, battle);
                }
            };
            let mut events = events;
            let chosen = f.sectors.drain(..);
            events.extend(chosen.map(|(obj, s)| Event::Sector { obj, sector: Some(s) }));
            f.kept.clear();
            f.protect.clear();
            f.returning.clear();
            self.settle_fallen();
            self.players.iter_mut().for_each(|p| p.drew_from_empty = false);
            for id in [&self.battlefield[..], &self.phased_out].concat() {
                if self.obj(id).touched {
                    self.objects.get_mut(id).touched = false;
                }
            }
            // [CR 312.7, 704.6f]
            let walks = self.leaves_phenomenon();
            if f.only_check && events.is_empty() && walks.is_none() {
                return;
            }
            f.ask = events.is_empty() && walks.is_none() && self.triggered.is_empty();
            // Everything has been settled, but it is again once the game comes back to this turn.
            if f.ask && std::mem::take(&mut f.yields) {
                f.ask = false;
                self.frames.push(Frame::Priority(f));
                return self.change_turn();
            }
            self.frames.push(Frame::Priority(f));
            if let Some(p) = walks {
                self.planeswalk(p);
            }
            if !events.is_empty() {
                self.turn.acted = true;
                self.propose(events);
            } else if walks.is_some() {
            } else if let Some(last) = self.triggered.iter().map(|t| t.id).max() {
                self.frames.push(Frame::Triggers(last));
            } else {
                self.check_for_loop();
            }
            return;
        }
        let Some(chosen) = self.chosen.take() else {
            self.show_what_is_open();
            let mut options = self.actions(f.holder);
            let holder = f.holder;
            self.frames.push(Frame::Priority(f));
            self.leave_the_circle(holder, &mut options);
            return self.ask(holder, Reason::Priority, Kind::Choose { options, reverses: None });
        };
        let player = f.holder;
        self.answer = None;
        if chosen == Choice::Pass {
            f.passed = f.passed.and(player);
            f.ask = false;
            // A team has passed when all of its players have. [CR 117.6, 805.5, 805.5a, 805.5b]
            if let Some(next) = self.next_to_act(player, f.passed.or(self.without_say())) {
                f.holder = next;
                return self.frames.push(Frame::Priority(f));
            }
            if let Some(&top) = self.stack.last() {
                self.push_priority(); // [CR 117.3b]
                self.begin_resolving(top);
            }
            return;
        }
        // The state to go back to if the action turns out to be illegal.
        self.frames.push(Frame::Priority(f));
        let what = match chosen {
            Choice::Cast(card) => {
                let s = Scope::new(card, player).paying(Paying::Cast);
                let g = self.as_played(player, card);
                let timing = g.casting_time(&s, self.is_sorcery_time(player));
                let timing = timing.unwrap_or_default();
                Some(What::Cast { card, free: false, form: None, timing })
            }
            Choice::CastAs { card, form } => {
                let g = self.with_form(card, form);
                let s = Scope::new(card, player).paying(Paying::Cast);
                let timing = g.casting_time(&s, g.is_sorcery_time(player)).unwrap_or_default();
                Some(What::Cast { card, free: false, form: Some(form), timing })
            }
            Choice::Activate { obj, ability } if !self.is_mana_ability(obj, ability) => {
                let i = ability as usize;
                Some(What::Activate {
                    source: obj,
                    which: self.chars(obj).ability_id(i),
                    ability: self.activated(obj, i).clone(),
                })
            }
            _ => None,
        };
        let special = matches!(
            chosen,
            Choice::Ignore { .. }
                | Choice::EndEffect(_)
                | Choice::Special { .. }
                | Choice::TurnFaceUp { .. }
                | Choice::Door { .. }
                | Choice::RollPlanarDie { .. }
        )
        .then(|| self.snapshot());
        let announce = what.map(|w| (w, self.snapshot()));
        // The same player gets priority again, and after them their team. [CR 117.3c, 805.5a]
        *self.frames.last_mut().unwrap() = Frame::Priority(Priority::new(player));
        match chosen {
            // [CR 116.2a, 305.1, 305.4, 701.18a]
            Choice::PlayLand(card) => self.frames.push(Frame::Land { player, card, side: 0 }),
            Choice::PlayBack(card) => self.frames.push(Frame::Land { player, card, side: 1 }),
            // [CR 116.2e, 116.2f, 116.2g, 116.2h, 116.2k]
            Choice::Special { obj, ability } => {
                let a = &self.chars(obj).abilities[ability];
                let x = self.special_of(player, obj, a).expect("it was offered");
                let given = self.chars(obj).ability_id(ability);
                let scope = Scope::new(obj, player).given(given);
                let cost = self.concrete(&x.cost, &scope).expect("it was offered");
                let does = SpecialDoes::Effects(x.effects.clone());
                self.special(player, cost, scope, does, special.expect("just made"));
            }
            // The same player has priority afterward. [CR 116.1, 116.2d, 116.3]
            Choice::Ignore { obj, ability } => {
                let Ability::Cant { unless_paid: Some(cost), .. } =
                    &self.chars(obj).abilities[ability]
                else {
                    unreachable!("it was offered")
                };
                let (cost, scope) = (cost.clone(), Scope::new(obj, player));
                let ability = self.chars(obj).ability_id(ability);
                let event = Event::Ignore { player, obj, ability };
                self.special(player, cost, scope, vec![event].into(), special.expect("just made"));
            }
            // [CR 116.2c]
            Choice::EndEffect(i) => {
                let e = &self.lasting[i];
                let (cost, scope) = (e.end.clone().expect("it was offered"), e.scope.clone());
                let does = vec![Event::EndEffect { at: e.timestamp }].into();
                self.special(player, cost, scope, does, special.expect("just made"));
            }
            // [CR 116.2m, 709.5e]
            Choice::Door { obj, half } => {
                let cost = self.unlock_cost(obj, half).expect("it was offered");
                let does = vec![Event::Door { obj, half, by: player, unlock: true }].into();
                let scope = Scope::new(obj, player);
                self.special(player, cost, scope, does, special.expect("just made"));
            }
            // [CR 116.2i, 901.9]
            Choice::RollPlanarDie { cost } => {
                let who = crate::card::Ref::You;
                let roll = crate::card::Effect::RollPlanarDie { who, special: true };
                let does = SpecialDoes::Effects([roll].into());
                let scope = Scope::new(Object::RULES, player);
                let cost = Self::planar_cost(cost);
                self.special(player, cost, scope, does, special.expect("just made"));
            }
            // [CR 116.2b, 701.40b, 702.37e]
            Choice::TurnFaceUp { obj, way } => {
                let (cost, mega) = self.ways_up(obj).swap_remove(way);
                let mut events = vec![Event::TurnFaceUp { obj, x: None }];
                // As it is turned face up. [CR 702.37b, 708.11]
                if mega {
                    let kind = CounterKind::new("+1/+1");
                    let on = obj.into();
                    events.push(Event::PutCounters {
                        on,
                        kind,
                        count: 1,
                        by: player,
                        effect: false,
                        had: 0,
                    });
                }
                self.special(
                    player,
                    cost,
                    Scope::new(obj, player),
                    events.into(),
                    special.expect("just made"),
                );
            }
            Choice::Activate { obj, ability } if announce.is_none() => {
                self.frames.push(Frame::ManaAbility(self.mana_ability(player, obj, ability)));
            }
            _ => {
                let (what, before) = announce.expect("not offered at priority");
                self.announce(player, what, Some(before));
            }
        }
    }

    /// Something happened just before a player was to act, so look for state-based
    /// actions and triggers again. [CR 117.5]
    pub(crate) fn recheck_priority(&mut self) {
        if let Some(Frame::Priority(f)) = self.frames.last_mut() {
            f.ask = false;
        }
    }

    pub(crate) fn snapshot(&mut self) -> Arc<Game> {
        let log = std::mem::take(&mut self.log); // Not part of the state.
        let before = Arc::new(self.clone());
        self.log = log;
        before
    }

    /// Put abilities that have triggered on the stack, one at a time. [CR 603.3b]
    fn step_triggers(&mut self, last: ObjId) {
        // [CR 603.7b]
        if let Some(i) = self.triggered.iter().position(|t| !t.or.is_empty()) {
            let t = &self.triggered[i];
            let causes: Vec<_> = [&t.cause].into_iter().chain(&t.or).cloned().collect();
            let about = |c: &Cause| {
                let object = c.objects.first().map(|o| Entity::Object(*o));
                object.or(c.player.map(Entity::Player))
            };
            let mut from: Vec<_> = causes.iter().filter_map(about).collect();
            from.sort();
            from.dedup();
            let controller = t.controller;
            self.frames.push(Frame::Triggers(last));
            if let Some(chosen) = self.take_entities() {
                let t = &mut self.triggered[i];
                t.cause = causes.into_iter().find(|c| about(c) == Some(chosen[0])).unwrap();
                t.or.clear();
            } else {
                let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                self.ask(controller, Reason::WhichEvent, kind);
            }
            return;
        }
        // The active player's go first, so they end up lowest. Those that triggered
        // from other abilities triggering come after all others.
        let turn = |second| {
            let now = |t: &&Pending| t.id <= last && t.second == second;
            self.apnap().find(|p| self.triggered.iter().filter(now).any(|t| t.controller == *p))
        };
        let Some((player, second)) =
            [false, true].into_iter().find_map(|s| turn(s).map(|p| (p, s)))
        else {
            // Those of players who have left the game never do. [CR 800.4d]
            return self.triggered.retain(|t| t.id > last);
        };
        // A team orders all of theirs together. [CR 805.7]
        let player = self.primary(player);
        let now = |t: &Pending| {
            t.id <= last && t.second == second && self.same_side(t.controller, player)
        };
        let waiting = self.triggered.iter().enumerate().filter(|(_, t)| now(t));
        let options: Vec<_> = waiting
            .map(|(i, t)| Choice::Trigger { source: t.ability.source, waiting: i })
            .collect();
        self.frames.push(Frame::Triggers(last));
        let i = match self.take_choice() {
            Some(i) => i,
            None if options.len() == 1 => 0,
            None => {
                let kind = Kind::Choose { options, reverses: None };
                return self.ask(player, Reason::TriggerOrder, kind);
            }
        };
        let Choice::Trigger { waiting, .. } = options[i] else { unreachable!() };
        let t = self.triggered.remove(waiting);
        self.announce(t.controller, What::Trigger(Box::new(t)), None);
    }

    /// Whether a player with priority could cast a sorcery. [CR 307.1, 307.5]
    // [CR 505.6a, 505.6b]
    pub(crate) fn is_sorcery_time(&self, p: PlayerId) -> bool {
        self.turn.step.is_main() && self.is_active(p) && self.stack.is_empty()
    }

    /// What a player with priority may do. [CR 117.1]
    // [CR 117.1b, 117.1d]
    fn actions(&self, p: PlayerId) -> Vec<Choice> {
        let mut out = vec![Choice::Pass];
        let means = self.means(p);
        let cants = self.cants_for(p);
        // [CR 117.1a, 302.1, 306.1, 307.1, 310.1, 702.8a, 301.1, 304.1]
        let sorcery_time = self.is_sorcery_time(p);
        for o in self.playable(p) {
            let g = self.as_played(p, o);
            let c = g.chars(o);
            if c.is(CardType::Land) {
                // [CR 305.1, 305.9, 300.2a]
                if sorcery_time && self.could_play_land(p, o) {
                    out.push(Choice::PlayLand(o));
                }
            } else if g.could_cast(p, o, sorcery_time, &means, &cants) {
                out.push(Choice::Cast(o));
            }
        }
        out.extend(self.casts_as(p));
        out.extend(self.activations(p, sorcery_time, &means, &cants));
        out.extend(self.ignorable(p));
        out.extend(self.turnable(p, &means));
        out.extend(self.unlockable(p, &means));
        out.extend(self.planar_rolls(p, &means));
        for (i, e) in self.lasting.iter().enumerate().filter(|(_, e)| e.scope.you == p) {
            if let Some(cost) = &e.end
                && self.could_pay_with(p, cost, &e.scope, &means)
            {
                out.push(Choice::EndEffect(i));
            }
        }
        out.extend(self.specials(p, &means));
        out.extend(self.instant_mana(p, &means));
        out.extend(means.abilities);
        out
    }

    /// Whether it is the source of a triggered ability that hasn't left the stack yet.
    pub(crate) fn has_triggered(&self, obj: ObjId) -> bool {
        let on_stack = self.stack.iter().any(
            |o| matches!(&self.obj(*o).kind, ObjKind::Ability(a) if a.source == obj && a.triggered),
        );
        on_stack || self.triggered.iter().any(|t| t.ability.source == obj)
    }

    /// What has to happen now, or first a choice which of several legendary
    /// permanents to keep, unless one is in `kept`.
    // Before anyone receives priority. [CR 117.2d]
    // [CR 119.6, 121.4, 704.3, 704.5a, 704.5b, 704.5c, 704.5f, 704.5g, 704.5i, 728.3, 730.3, 302.7, 405.6f, 704.1, 704.2, 704.4]
    fn state_based_actions(
        &self,
        Priority { kept, protect, returning, .. }: &Priority,
    ) -> Result<Vec<Event>, Unsettled> {
        let mut out = vec![];
        for player in self.apnap() {
            let p = self.player(player);
            if self.cant_lose(player) {
                // Nothing happens, so these aren't actions to repeat. [CR 104.3b, 704.3]
            } else if p.life <= 0 && !self.outlives(player) {
                // Of a team, if it shares its life total. [CR 704.6a, 810.8c]
                out.push(Event::LoseGame { player, reason: LossReason::Life });
            } else if p.drew_from_empty {
                out.push(Event::LoseGame { player, reason: LossReason::EmptyLibrary });
            } else if self.counters_on(player.into(), &POISON) >= self.config.deadly_poison() {
                // [CR 122.1f, 704.5c]
                out.push(Event::LoseGame { player, reason: LossReason::Poison });
            } else if self.is_overrun(player) {
                out.push(Event::LoseGame { player, reason: LossReason::CommanderDamage });
            }
            out.extend(self.finished_dungeon(player));
        }
        out.extend(self.finished_schemes());
        for &obj in &self.battlefield {
            let c = self.chars(obj);
            // [CR 702.179a, 704.5aa]
            if c.has(Keyword::StartYourEngines) {
                let player = self.obj(obj).controller.expect("it is a permanent");
                let starts = Event::Speed { player, to: 1 };
                if self.player(player).speed.is_none() && !out.contains(&starts) {
                    out.push(starts);
                }
            }
            if let Some(over) = self.finished_saga(obj) {
                out.push(over);
                continue;
            }
            // [CR 704.5q, 122.3]
            let counters = &self.obj(obj).counters;
            if counters.len() > 1 {
                let kinds = ["+1/+1", "-1/-1"].map(CounterKind::new);
                let [plus, minus] = [0, 1].map(|i| counters.get(&kinds[i]).copied().unwrap_or(0));
                let count = plus.min(minus);
                if count > 0 {
                    let from = Entity::Object(obj);
                    out.extend(kinds.map(|kind| Event::RemoveCounters {
                        from,
                        kind,
                        count,
                        by: None,
                    }));
                }
            }
            // [CR 122.4, 704.5r]
            for a in &c.abilities {
                if let Ability::MaxCounters { kind, n } = a
                    && let Some(count) = counters.get(kind).and_then(|m| m.checked_sub(*n))
                    && count > 0
                {
                    let (from, kind) = (Entity::Object(obj), kind.clone());
                    out.push(Event::RemoveCounters { from, kind, count, by: None });
                }
            }
            let to_graveyard = |cause| simple_move(obj, Zone::Graveyard, cause);
            // [CR 122.1e, 306.9, 704.5i]
            if c.is(CardType::Planeswalker) && c.loyalty == Some(0) {
                out.push(to_graveyard(MoveCause::StateBased));
                continue;
            }
            if c.is(CardType::Battle) {
                // [CR 122.1g, 310.7, 310.8, 704.5v, 704.5w]
                let siege = c.is_siege();
                if c.defense == Some(0) && !(siege && self.has_triggered(obj)) {
                    out.push(to_graveyard(MoveCause::StateBased));
                    continue;
                }
                // [CR 310.11, 704.5x, 704.5y]
                let o = self.obj(obj);
                let you = o.controller.expect("it is a permanent");
                let can = self.protectors(c, you);
                let attacked = self.turn.attackers.iter().any(|a| a.target == Some(obj.into()));
                let settled = match o.protector.filter(|p| self.is_playing(*p)) {
                    Some(p) => can.contains(&p),
                    None => attacked,
                };
                let chosen = protect.iter().find(|(o, _)| *o == obj).map(|(_, p)| *p);
                match (settled, chosen, &can[..]) {
                    (true, ..) => {}
                    (_, _, []) => {
                        out.push(to_graveyard(MoveCause::StateBased));
                        continue;
                    }
                    (_, Some(by), _) | (_, _, &[by]) => {
                        out.push(Event::Protect { battle: obj, by });
                    }
                    _ => {
                        let from = can.into_iter().map(Entity::Player).collect();
                        return Err(Unsettled { player: you, about: About::Protector(obj), from });
                    }
                }
            }
            // [CR 303.4c, 303.4d, 704.5m]
            if c.is_aura() {
                let o = self.obj(obj);
                let you = o.controller.expect("it is a permanent");
                if !o.attached.is_some_and(|host| self.can_attach(obj, host, you)) {
                    if o.is_bestowed() {
                        out.push(Event::Unattach { obj, from: None }); // [CR 702.103f]
                        continue;
                    }
                    out.push(to_graveyard(MoveCause::StateBased));
                    continue;
                }
            } else if let Some(host) = self.obj(obj).attached
                && !self.can_attach(obj, host, self.obj(obj).controller.expect("a permanent"))
            {
                out.push(Event::Unattach { obj, from: None }); // [CR 301.5c, 704.5n, 704.5p]
            }
            if !c.is(CardType::Creature) {
                continue;
            }
            let toughness = c.toughness.unwrap_or(0); // [CR 208.5]
            let Object { damage, touched, .. } = *self.obj(obj);
            if toughness <= 0 {
                out.push(to_graveyard(MoveCause::ZeroToughness));
            } else if (touched || damage >= toughness as u32)
                && !self.cant_happen(&Event::Destroy { obj, by: DestroyedBy::Damage })
            {
                // [CR 702.2b, 702.12b, 704.5g, 704.5h]
                out.push(Event::Destroy { obj, by: DestroyedBy::Damage });
            }
        }
        let leave = |obj: ObjId, out: &mut Vec<Event>| {
            let leaving = |e: &Event| match e {
                Event::Move(m) => m.obj == obj,
                Event::Destroy { obj: o, .. } => *o == obj,
                _ => false,
            };
            if !out.iter().any(leaving) {
                out.push(simple_move(obj, Zone::Graveyard, MoveCause::StateBased));
            }
        };
        // [CR 704.5j]
        // It is enough to have one name in common, and what has none has nothing in common.
        // [CR 201.2a, 201.3a]
        let mut legends: BTreeMap<(PlayerId, &str), Vec<ObjId>> = BTreeMap::new();
        for &obj in &self.battlefield {
            let c = self.chars(obj);
            if c.supertypes.contains(Supertype::Legendary) {
                let p = self.obj(obj).controller.expect("it is a permanent");
                for name in c.names() {
                    legends.entry((p, name)).or_default().push(obj);
                }
            }
        }
        legends.retain(|_, v| v.len() > 1);
        for p in self.apnap() {
            for ((_, _), same) in legends.iter().filter(|(k, _)| k.0 == p) {
                let Some(keep) = same.iter().find(|o| kept.contains(o)) else {
                    let from = same.iter().map(|o| Entity::Object(*o)).collect();
                    return Err(Unsettled { player: p, about: About::Legends, from });
                };
                for &obj in same.iter().filter(|o| *o != keep) {
                    leave(obj, &mut out);
                }
            }
        }
        // Of those that have been one for the shortest time, only a single one stays.
        // Only those within the range of its controller matter for one. [CR 704.5k, 205.4f, 801.12]
        let worlds = self.battlefield.iter();
        let worlds: Vec<_> = worlds.filter_map(|o| Some((self.obj(*o).world_since?, *o))).collect();
        for (since, obj) in &worlds {
            let you = self.obj(*obj).controller.unwrap_or(self.turn.active);
            let near = |other: ObjId| self.in_range(you, other.into());
            if worlds.iter().any(|(s, o)| o != obj && s >= since && near(*o)) {
                leave(*obj, &mut out);
            }
        }
        // [CR 303.7a, 704.5z]
        let mut roles: BTreeMap<(Entity, PlayerId), Vec<&Object>> = BTreeMap::new();
        for &obj in &self.battlefield {
            let o = self.obj(obj);
            if let (Some(host @ Entity::Object(_)), Some(you)) = (o.attached, o.controller)
                && self.chars(obj).subtypes.iter().any(|s| s.name() == "Role")
            {
                roles.entry((host, you)).or_default().push(o);
            }
        }
        for mut same in roles.into_values() {
            same.sort_by_key(|o| (o.timestamp, o.id));
            same.pop();
            same.iter().for_each(|o| leave(o.id, &mut out));
        }
        // [CR 111.7, 407.4, 704.5d, 704.5e, 707.10a]
        let elsewhere = self.players.iter().flat_map(|p| [&p.library, &p.hand, &p.graveyard]);
        let outside = self.players.iter().map(|p| &p.outside); // [CR 707.13]
        for &obj in elsewhere.chain([&self.exile, &self.ante]).chain(outside).flatten() {
            let gone = matches!(self.obj(obj).kind, ObjKind::Copy(_) | ObjKind::Token(_));
            if gone && !self.is_kept_ready(obj) {
                out.push(Event::Cease { obj });
            }
        }
        // [CR 704.6d, 903.9a]
        for player in self.apnap() {
            let from = self.fallen(player);
            match returning.iter().find(|(p, _)| *p == player) {
                _ if from.is_empty() => {}
                Some((_, chosen)) => {
                    let go = |o: &ObjId| simple_move(*o, Zone::Command, MoveCause::StateBased);
                    out.extend(chosen.iter().map(go));
                }
                None => return Err(Unsettled { player, about: About::Commanders, from }),
            }
        }
        Ok(out)
    }
}
