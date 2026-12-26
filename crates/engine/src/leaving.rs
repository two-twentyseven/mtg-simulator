//! Players who leave a game that goes on without them. CR 800.4

use crate::{
    card::Filter,
    combat::Declare,
    decision::{Choice, Kind, Reason},
    eval::Scope,
    event::{Event, Move, MoveCause},
    frame::Frame,
    layers::Lasts,
    state::{Game, ObjKind, Player, PlayerSet, Zone},
    types::{Entity, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};

/// What is remembered of a player who has left the game.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Left {
    /// The cards that left with them.
    pub(crate) cards: Vec<(crate::types::CardId, Zone)>,
    /// How many cards were in their hand. [CR 800.4i]
    pub(crate) hand: usize,
    /// The cards in their hand, library, and graveyard, and the permanents they controlled.
    /// [CR 800.4i]
    pub(crate) had: Vec<ObjId>,
    /// The names of their face-down permanents and spells and foretold cards, which were shown to
    /// everybody. [CR 702.143f, 708.9]
    pub(crate) shown: Vec<std::sync::Arc<str>>,
    /// Their next turn would have begun since. [CR 800.4m, 702.26n]
    pub(crate) turn_passed: bool,
}

impl Player {
    /// Whether they haven't lost the game or left it. [CR 104.5]
    pub fn is_playing(&self) -> bool {
        self.lost.is_none()
    }
}

/// A question for a player who has left, until it is settled who answers it. [CR 800.4g]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct StandIn {
    pub(crate) of: PlayerId,
    pub(crate) by: Option<PlayerId>,
}

impl Game {
    /// How many cards they have in hand, or had when they left. [CR 800.4i]
    pub(crate) fn hand_size(&self, p: &Player) -> usize {
        p.left.as_ref().map_or(p.hand.len(), |l| l.hand)
    }

    /// Of what players who have left had, what this describes: "the cards in that player's
    /// graveyard", "the creatures that player controls". [CR 800.4i]
    pub(crate) fn had_by_the_departed(&self, what: &[Filter], s: &Scope) -> Vec<ObjId> {
        let mut out = vec![];
        if self.players.iter().all(|p| p.left.is_none()) {
            return out;
        }
        let whose = |f: &Filter| matches!(f, Filter::OwnedBy(_) | Filter::ControlledBy(_));
        let Some(Filter::OwnedBy(r) | Filter::ControlledBy(r)) = what.iter().find(|f| whose(f))
        else {
            return out;
        };
        let rest: Vec<_> = what.iter().filter(|f| !whose(f)).cloned().collect();
        let anywhere = rest.iter().any(|f| matches!(f, Filter::In(_)));
        for p in self.ref_players(r, s) {
            let Some(left) = &self.player(p).left else { continue };
            // Not twice if it has come under the control of somebody it is counted for as well.
            out.extend(left.had.iter().copied().filter(|o| {
                let there = anywhere || self.obj(*o).zone == Zone::Battlefield;
                there && self.has_qualities(Entity::Object(*o), &rest, s)
            }));
        }
        out
    }

    pub fn is_playing(&self, p: PlayerId) -> bool {
        self.player(p).is_playing()
    }
    fn is_smaller(&self) -> bool {
        self.players.iter().any(|p| !p.is_playing())
    }

    /// Before anything else happens: whoever has just lost leaves the game, with all they own, and
    /// what they still control is exiled. Whether that was so.
    // This isn't a state-based action. [CR 800.4a, 800.4c, 405.6h, 104.5]
    pub(crate) fn see_off(&mut self) -> bool {
        if !self.is_smaller() {
            return false;
        }
        if self.players.iter().any(|p| p.lost.is_some() && p.left.is_none()) {
            for p in self.each_seat().filter(|p| !self.is_playing(*p)).collect::<Vec<_>>() {
                self.hand_over_phenomena(p);
            }
            self.drop_their_work();
            // Another player finishes casting or activating something, or paying, and what is
            // about to happen happens.
            let busy = |f: &Frame| {
                matches!(
                    f,
                    Frame::Announce(_) | Frame::Pay(_) | Frame::ManaAbility(_) | Frame::Events(_)
                )
            };
            if self.frames.iter().any(busy) {
                return false;
            }
            self.pass_on_priority();
            (self.pending, self.answer, self.chosen, self.stand_in) = (None, None, None, None);
            let leaving = (0..self.players.len()).map(|i| PlayerId(i as u8));
            let leaving: Vec<_> = leaving
                .filter(|p| self.player(*p).lost.is_some() && self.player(*p).left.is_none())
                .collect();
            // [CR 726.4, 727.4]
            let titles = self.titles.iter().filter(|(_, p)| leaving.contains(p));
            let next = self.apnap().next();
            let titles: Vec<_> = titles
                .filter_map(|(title, _)| Some(Event::Take { player: next?, title: *title }))
                .collect();
            // The next planar controller is settled before that. [CR 800.4p, 901.10]
            let planes = self.planes_leaving(&leaving);
            for p in &leaving {
                self.before_leaving(*p);
            }
            let away = self.away_from(&planes);
            let leave = Event::Leave { players: leaving, gone: vec![] };
            self.commit_aside([vec![leave], away, titles].concat());
            let over = self.after_leaving(planes);
            if !over.is_empty() {
                self.commit_aside(over);
            }
            return true;
        }
        let exile: Vec<_> = self
            .battlefield
            .iter()
            .chain(&self.stack)
            .filter(|o| self.obj(**o).controller.is_some_and(|p| !self.is_playing(p)))
            .map(|o| Event::Move(Move::new(*o, Zone::Exile, MoveCause::Left)))
            .collect();
        let any = !exile.is_empty();
        if any {
            self.commit_aside(exile);
        }
        any
    }
    /// Commit these without disturbing whoever has yet to look at what was committed before.
    fn commit_aside(&mut self, events: Vec<Event>) {
        let before = std::mem::take(&mut self.committed);
        self.commit(events);
        self.committed = before;
    }

    /// What somebody who has lost was doing isn't finished, and their spells and abilities don't
    /// go on resolving, unless another player is in the middle of an action because of them.
    fn drop_their_work(&mut self) {
        self.others_declare();
        let gone = |p: PlayerId| !self.is_playing(p);
        let whose = |f: &Frame| match f {
            Frame::Announce(f) => Some(f.player()),
            Frame::Pay(f) => Some(f.player()),
            Frame::ManaAbility(f) => Some(f.player()),
            _ => None,
        };
        let theirs = |f: &Frame| match f {
            Frame::Run(f) => gone(f.you()),
            f => whose(f).is_some_and(gone),
        };
        let busy = self.frames.iter().rposition(|f| whose(f).is_some_and(|p| !gone(p)));
        let from = busy.map_or(0, |i| i + 1);
        if let Some(i) = self.frames[from..].iter().position(theirs) {
            self.frames.truncate(from + i);
            self.paid = None;
            (self.pending, self.answer, self.chosen) = (None, None, None);
        }
    }

    /// The rest of a team whose primary player leaves while they declare attackers or blockers does it
    /// afresh. If there is nobody else, nothing is declared. That is no matter for the other players who
    /// are about to block. [CR 802.4, 805.10b, 805.10d]
    fn others_declare(&mut self) {
        let mut i = 0;
        while i < self.frames.len() {
            let begun = match &self.frames[i] {
                Frame::Attack(f) if !self.is_playing(self.turn.active) => {
                    let new = self.primary(self.turn.active);
                    let next = self.is_playing(new).then_some(Frame::Attack(Declare::Choose));
                    Some((next, matches!(f, Declare::Choose)))
                }
                // Whoever is to be attacked may be the one who leaves.
                Frame::Attack(Declare::Band { .. }) => {
                    Some((Some(Frame::Attack(Declare::Choose)), false))
                }
                Frame::Block(p, f) if !self.is_playing(*p) => {
                    let next = Frame::Block(self.primary(*p), Declare::Choose);
                    Some((Some(next), matches!(f, Declare::Choose)))
                }
                _ => None,
            };
            if let Some((next, fresh)) = begun {
                if !fresh || next.is_none() {
                    self.frames.truncate(i + 1);
                    self.paid = None;
                    (self.pending, self.answer, self.chosen) = (None, None, None);
                }
                match next {
                    Some(f) => self.frames[i] = f,
                    None => self.frames.truncate(i),
                }
            }
            i += 1;
        }
    }

    /// If they had priority, the next player gets it. [CR 800.4a]
    pub(crate) fn pass_on_priority(&mut self) {
        let mut frames = std::mem::take(&mut self.frames);
        for f in &mut frames {
            let Frame::Priority(f) = f else { continue };
            f.holder = self.next_to_act(f.holder, self.without_say()).unwrap_or(f.holder);
            f.ask = false;
        }
        self.frames = frames;
    }

    /// Everything they own leaves the game, and what they alone made possible ends. Returns the
    /// permanents that were there.
    // Phased-out ones don't make anything trigger. [CR 800.4a, 702.26k]
    pub(crate) fn leave(&mut self, p: PlayerId) -> Vec<ObjId> {
        let all: Vec<_> = self.objects.iter().filter(|o| o.departed.is_none()).collect();
        // [CR 702.106e, 702.143f, 708.9]
        let hidden = all.iter().filter(|o| {
            let public = !o.zone.is_hidden();
            o.owner == p && o.face_down.is_some() && public
        });
        let hidden: Vec<_> = hidden.map(|o| o.id).collect();
        let is_card = |k: &ObjKind| matches!(k, ObjKind::Card(_) | ObjKind::Merged(_));
        let theirs = all.iter().filter(|o| {
            // Their abilities and copies cease to exist.
            let ceases = o.zone == Zone::Stack && o.controller == Some(p) && !is_card(&o.kind);
            o.owner == p && o.zone != Zone::Ante || ceases
        });
        let theirs: Vec<_> = theirs.map(|o| o.id).collect();
        // Phased out, with nobody left who would control it. If somebody else has it now, that goes on
        // until the effect ends. [CR 800.4a, 800.4c]
        let mut held = vec![];
        for o in &self.phased_out {
            let o = self.obj(*o);
            let stays = |q: Option<PlayerId>| q.is_some_and(|q| q != p && self.is_playing(q));
            if o.owner != p && !stays(o.first_controller) && !stays(o.controller) {
                held.push(o.id);
            }
        }
        self.show(&hidden, PlayerSet::ALL);
        let whole = hidden.iter().map(|o| self.obj(*o)).filter(|o| self.parts(o).is_empty());
        let whole = whole.map(|o| self.face_up_chars(o).name.clone());
        let theirs_there = self.objects.iter().filter(|o| o.departed.is_none() && o.owner == p);
        let parts = theirs_there.flat_map(|o| self.hidden_parts(o));
        let shown = whole.chain(parts).collect();
        // Somebody else owns a planar deck that everybody uses now. [CR 901.15b]
        let own = self.cards_there().into_iter();
        // What is in the ante zone stays. [CR 800.4n]
        let own = own.filter(|(_, o)| o.zone != Zone::Ante);
        let own = own.filter(|(c, o)| self.card(*c).owner == p && o.owner == p);
        let cards = own.map(|(c, o)| (c, o.zone)).collect();
        let mut had: Vec<_> = self.controlled_by(p).collect();
        let player = &mut self.players[p.index()];
        for zone in [&player.hand, &player.library, &player.graveyard] {
            had.extend(zone.iter().copied());
        }
        let hand = player.hand.len();
        player.left = Some(Left { cards, hand, had, shown, turn_passed: false });
        (player.marker, player.companion) = (None, None);
        player.mana.clear();
        player.tops.clear();
        let mut gone = vec![];
        for id in theirs {
            self.remove_from_combat(id);
            if self.obj(id).phased.is_none() && self.obj(id).zone == Zone::Battlefield {
                gone.push(id);
            }
            self.phased_out.retain(|o| *o != id);
            self.ceases(id);
        }
        // It is exiled from where it is. [CR 702.26n]
        for id in held {
            self.phased_out.retain(|o| *o != id);
            self.battlefield.push(id);
            self.objects.get_mut(id).phased = None;
            self.move_object(&mut Move::new(id, Zone::Exile, MoveCause::Left));
        }
        // What attacks them goes on attacking nobody. [CR 800.4e]
        self.in_each_turn(|turn| {
            for a in &mut turn.attackers {
                a.target.take_if(|t| *t == Entity::Player(p));
            }
        });
        // The rest of a team goes on with a turn that they share.
        if p == self.turn.active {
            self.turn.active = self.primary(p);
        }
        self.in_control = self.in_control.filter(|(by, _)| *by != p);
        self.controls_no_other_turn(p);
        self.to_control.retain(|(who, by, _)| *by != p && *who != p);
        self.triggered.retain(|t| t.controller != p); // [CR 800.4d]
        self.titles.retain(|_, who| *who != p);
        gone
    }

    /// A turn that somebody who has left would have begun doesn't begin, and neither do things
    /// last until then any longer. [CR 800.4k, 800.4m]
    pub(crate) fn turn_passes(&mut self, p: PlayerId) {
        let team: Vec<_> = (0..self.players.len()).map(|i| PlayerId(i as u8)).collect();
        let team: Vec<_> = team.into_iter().filter(|q| self.same_side(p, *q)).collect();
        for q in &team {
            if let Some(left) = &mut self.players[q.index()].left {
                left.turn_passed = true;
            }
        }
        self.lasting.retain(|e| match e.lasts {
            Lasts::NextTurnOf(q)
            | Lasts::NextStepOf(_, q)
            | Lasts::AfterUntapOf(q)
            | Lasts::EndOfTurnOf(q, _) => !team.contains(&q),
            _ => true,
        });
    }

    /// Whether this can't happen any more because it is about a player who has left the game.
    /// [CR 800.4b, 800.4d, 800.4e]
    pub(crate) fn concerns_nobody(&self, e: &Event) -> bool {
        if !self.is_smaller() {
            return false;
        }
        let player = match e {
            Event::Damage { target: Entity::Player(p), .. }
            | Event::PutCounters { on: Entity::Player(p), .. } => *p,
            Event::Move(Move { to: Zone::Battlefield | Zone::Stack, controller, .. }) => {
                let Some(p) = controller else { return false };
                *p
            }
            Event::CreateToken { by, .. }
            | Event::CreateTokens { by, .. }
            | Event::CopyCard { by, .. }
            | Event::CopyNamedCard { by, .. }
            | Event::PutOnStack { controller: by, .. }
            | Event::ControlNextTurn { by, .. } => *by,
            Event::Draw { player }
            | Event::DrawCards { player, .. }
            | Event::DrawFromEmpty { player }
            | Event::GainLife { player, .. }
            | Event::LoseLife { player, .. }
            | Event::AddMana { player, .. }
            | Event::Get { player, .. }
            | Event::Take { player, .. }
            | Event::Own { player, .. }
            | Event::Tempted { player }
            | Event::Speed { player, .. }
            | Event::EnterDungeon { player, .. }
            | Event::EnterRoom { player, .. }
            | Event::CreateEmblem { player, .. }
            | Event::WinGame { player } => *player,
            _ => return false,
        };
        !self.is_playing(player)
    }

    /// Who answers a question for somebody who has left the game: `None` if that has been settled
    /// otherwise.
    // [CR 800.4f, 800.4g, 800.4h]
    pub(crate) fn answers_for(&mut self, p: PlayerId, reason: Reason) -> Option<PlayerId> {
        if self.is_playing(p) {
            return Some(p);
        }
        // Costs aren't paid.
        if reason == Reason::MayPay {
            self.answer = Some(crate::decision::Answer::YesNo(false));
            return None;
        }
        let running = self.frames.iter().find_map(|f| match f {
            Frame::Run(f) if self.is_playing(f.you()) => Some(f.you()),
            _ => None,
        });
        let Some(you) = running else { return Some(self.next_player(p)) };
        if let Some(StandIn { of, by: Some(by) }) = self.stand_in
            && of == p
        {
            self.stand_in = None;
            return Some(by);
        }
        let from = self.stand_ins(you, p);
        if let [one] = from[..] {
            return Some(one);
        }
        self.stand_in = Some(StandIn { of: p, by: None });
        let options = from.into_iter().map(Choice::Player).collect();
        self.ask(you, Reason::StandIn, Kind::Choose { options, reverses: None });
        None
    }
    /// The answer to that. The question itself comes up again.
    pub(crate) fn settle_stand_in(&mut self) {
        let Some(StandIn { of, by: None }) = self.stand_in else { return };
        self.stand_in = None;
        let you = self.frames.iter().find_map(|f| match f {
            Frame::Run(f) if self.is_playing(f.you()) => Some(f.you()),
            _ => None,
        });
        if let (Some(you), Some(i)) = (you, self.take_choice()) {
            let by = self.stand_ins(you, of).get(i).copied();
            self.stand_in = Some(StandIn { of, by });
        }
    }
}
