//! Several turns at the same time: the turn markers of Grand Melee games. CR 807.
//!
//! The game goes on with one turn at a time, which is in `Game::turn` as always, and whose stack
//! is `Game::stack`. Those of the other markers are here meanwhile. Another one gets its turn
//! whenever players would begin to pass, so that whatever was going on has been settled.

use serde::{Deserialize, Serialize};

use crate::{
    event::Event,
    frame::Frame,
    state::{Attacks, Config, ExtraTurn, Game, Player, PlayerSet, Turn},
    types::{Entity, ObjId, PlayerId},
    view::AbilityId,
};

/// How many seats there are for each marker. [CR 807.4a, 807.4b, 807.4d]
const SEATS: usize = 4;

/// A turn marker. [CR 807.4]
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct TurnMarker {
    /// In the order in which they were handed out, from 1. [CR 807.4b]
    pub number: u8,
    pub holder: PlayerId,
    /// Whether its turn has begun. Otherwise it waits until the next one is far enough away.
    /// [CR 807.4d]
    pub(crate) going: bool,
    /// This is an extra turn before the holder's next one, which they have after that.
    /// [CR 807.4i, 807.4j]
    before_own: bool,
    /// How many times it has been designated for removal. [CR 807.4e, 807.4g]
    pub(crate) removals: u32,
    /// The objects that were gone when its turn began, which nothing in that turn is about.
    gone: Vec<ObjId>,
    /// Its turn, unless the game goes on with this one.
    away: Option<Box<Away>>,
}

/// What belongs to a turn while the game goes on with another one.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Away {
    pub turn: Turn,
    pub stack: Vec<ObjId>,
    frames: Vec<Frame>,
    in_control: Option<(PlayerId, u64)>,
    /// What each player has done during it.
    counts: Vec<Counts>,
    /// How often abilities have been used during it.
    used: Vec<(ObjId, Vec<(AbilityId, u32)>)>,
}

/// What is counted for a player each turn.
#[derive(Clone, Default, Hash, Debug, Serialize, Deserialize)]
struct Counts {
    lands_played: u32,
    discarded: bool,
    expended: u32,
    descended: u32,
    dilemmas: u32,
    flipped: bool,
    drawn: u32,
    hurt: u32,
    life_lost: u32,
    drawn_in_step: u32,
    planar_rolls: u32,
}
impl Counts {
    fn exchange(&mut self, p: &mut Player) {
        use std::mem::swap;
        swap(&mut self.lands_played, &mut p.lands_played);
        swap(&mut self.discarded, &mut p.discarded);
        swap(&mut self.expended, &mut p.expended);
        swap(&mut self.descended, &mut p.descended);
        swap(&mut self.dilemmas, &mut p.dilemmas);
        swap(&mut self.flipped, &mut p.flipped);
        swap(&mut self.drawn, &mut p.drawn);
        swap(&mut self.hurt, &mut p.hurt);
        swap(&mut self.life_lost, &mut p.life_lost);
        swap(&mut self.drawn_in_step, &mut p.drawn_in_step);
        swap(&mut self.planar_rolls, &mut p.planar_rolls);
    }
}

impl Config {
    /// Everybody for themselves, with a range of influence of 1, attacking to the left, and with
    /// several turns at the same time. [CR 807.1, 807.2, 807.2a, 807.2b]
    pub fn grand_melee() -> Config {
        Config { turn_markers: true, ranges: vec![1], attacks: Attacks::Left, ..Config::default() }
    }
    /// [CR 807.1, 807.2c]
    pub(crate) fn check_markers(&self) -> Result<(), String> {
        if self.turn_markers && !self.teams.is_empty() {
            return Err("teams don't use turn markers".into());
        }
        Ok(())
    }
}

/// How many markers there are for this many players. There is always one. [CR 807.4a]
fn markers_for(players: usize) -> usize {
    (players / SEATS).max(1)
}

impl Game {
    /// The turn markers, in the order of their numbers. None, unless there can be several.
    pub fn markers(&self) -> &[TurnMarker] {
        &self.markers
    }
    /// The turns that the game isn't going on with now, with their stacks.
    pub(crate) fn turns_away(&self) -> impl Iterator<Item = (&TurnMarker, &Away)> {
        self.markers.iter().filter_map(|m| Some((m, m.away.as_deref()?)))
    }
    /// The number of the marker whose turn the game goes on with, or 0.
    pub(crate) fn marker(&self) -> u8 {
        self.markers.get(self.at_marker).map_or(0, |m| m.number)
    }
    /// Whether it is somebody's turn, whether or not the game is going on with it. [CR 807.4]
    pub(crate) fn has_turn(&self, p: PlayerId) -> bool {
        let away = |(m, a): (&TurnMarker, &Away)| m.going && a.turn.active == p;
        self.is_active(p) || self.turns_away().any(away)
    }
    /// Who controls this player because of an effect about their turn, and since when. [CR 724.1]
    pub(crate) fn turn_control(&self, p: PlayerId) -> Option<(PlayerId, u64)> {
        let away = self.turns_away().find(|(m, a)| m.going && a.turn.active == p);
        self.in_control.filter(|_| self.is_active(p)).or(away.and_then(|(_, a)| a.in_control))
    }
    /// Whoever leaves doesn't control another player's turn any longer. [CR 800.4a]
    pub(crate) fn controls_no_other_turn(&mut self, p: PlayerId) {
        for away in self.markers.iter_mut().filter_map(|m| m.away.as_deref_mut()) {
            away.in_control.take_if(|(by, _)| *by == p);
        }
    }
    /// Who gets priority for this stack: those within whose range its marker is or the controller
    /// of something on it. [CR 807.5a]
    pub(crate) fn has_say(&self, p: PlayerId) -> bool {
        if self.markers.is_empty() {
            return true;
        }
        let near = |q: PlayerId| self.in_range(p, Entity::Player(q));
        near(self.turn.active) || self.stack.iter().any(|o| self.in_range(p, (*o).into()))
    }

    /// How many seats further to the left this player sits, not counting those between them who have
    /// left the game. The two may have left it themselves, and still have a marker.
    fn seats_to(&self, from: PlayerId, to: PlayerId) -> usize {
        let n = self.players.len();
        let far = (to.index() + n - from.index()) % n;
        let there = |i: &usize| self.players[(from.index() + i) % n].is_playing();
        if far == 0 { 0 } else { 1 + (1..far).filter(there).count() }
    }
    /// Whether another marker is within three seats to this player's left. [CR 807.4d]
    fn is_near_left(&self, i: usize) -> bool {
        let here = self.markers[i].holder;
        let others = self.markers.iter().enumerate().filter(|(j, _)| *j != i);
        others.map(|(_, m)| self.seats_to(here, m.holder)).any(|n| n < SEATS)
    }
    /// Whether another marker is within three seats to this player's right. [CR 807.4i]
    fn is_near_right(&self, i: usize) -> bool {
        let here = self.markers[i].holder;
        let others = self.markers.iter().enumerate().filter(|(j, _)| *j != i);
        others.map(|(_, m)| self.seats_to(m.holder, here)).any(|n| n < SEATS)
    }
    /// The marker that is the next to the right of this seat: not one that is there.
    fn marker_to_right(&self, seat: PlayerId) -> Option<usize> {
        let n = self.players.len();
        let far = |m: &TurnMarker| (seat.index() + n - m.holder.index() - 1) % n;
        (0..self.markers.len()).min_by_key(|i| far(&self.markers[*i]))
    }

    /// Who has the first markers. [CR 807.4a]
    pub(crate) fn first_holders(&self) -> Vec<PlayerId> {
        let seats: Vec<_> = self.apnap().collect();
        (0..markers_for(seats.len())).map(|i| seats[SEATS * i]).collect()
    }
    /// The first markers are handed out: to the starting player, to whoever sits four seats to
    /// their left, and so on. All begin their turns. [CR 807.4a, 807.4b]
    pub(crate) fn hand_out_markers(&mut self) {
        let going = self.turn.number > 0;
        let blank = Away {
            turn: Turn { starting: self.turn.starting, ..Turn::before(self.turn.active) },
            stack: vec![],
            frames: vec![Frame::Turn],
            in_control: None,
            counts: vec![Counts::default(); self.players.len()],
            used: vec![],
        };
        for (i, holder) in self.first_holders().into_iter().enumerate() {
            let mut away = blank.clone();
            (away.turn.active, away.turn.regular) = (holder, holder);
            self.markers.push(TurnMarker {
                number: i as u8 + 1,
                holder,
                going: going && i == 0,
                before_own: false,
                removals: 0,
                gone: vec![],
                away: (i > 0).then(|| Box::new(away)),
            });
        }
        self.at_marker = 0;
    }

    /// The turn that the game goes on with has ended, or none has begun yet. The next one of this
    /// marker begins, unless it has to wait, or the marker is removed.
    /// [CR 807.4c, 807.4d, 807.4g, 807.4i, 807.4j]
    pub(crate) fn step_marker(&mut self) {
        if self.markers[self.at_marker].going {
            self.turn_of_marker_ends();
        }
        let i = self.at_marker;
        // Nobody else takes this one any more. [CR 807.4g]
        if self.markers[i].removals > 0 {
            self.remove_marker(i);
            // What a plane that was put away did is over. [CR 611.3a, 901.14b]
            return self.commit(vec![]);
        }
        if self.is_near_left(i) {
            return self.change_turn();
        }
        let holder = self.markers[i].holder;
        let owed = self.owed.iter().rposition(|e| e.player == holder);
        // One right after the last turn, one that has waited for this turn, or this turn.
        let (extra, before_own) = match (self.turn.extra.pop(), owed) {
            (Some(e), _) => (Some(e), false),
            (None, Some(n)) => (Some(self.owed.remove(n)), true),
            (None, None) => (None, false),
        };
        let ExtraTurn { player, skips } = extra.unwrap_or_else(|| {
            self.turn.regular = holder;
            ExtraTurn { player: holder, skips: vec![] }
        });
        (self.markers[i].going, self.markers[i].before_own) = (true, before_own);
        self.propose(vec![Event::TurnBegins { player, skips }]);
    }

    /// Who has the marker next, after a turn. [CR 807.4c, 807.4i, 807.4j]
    fn turn_of_marker_ends(&mut self) {
        let i = self.at_marker;
        let holder = self.markers[i].holder;
        let extra = std::mem::take(&mut self.turn.extra);
        let (mine, others): (Vec<_>, Vec<_>) = extra.into_iter().partition(|e| e.player == holder);
        // They won't have a marker then, so they wait for their next turn. [CR 807.4j]
        self.owed.extend(others);
        self.markers[i].going = false;
        if self.markers[i].removals > 0 {
            return self.owed.extend(mine);
        }
        // This was before their next turn, which still comes.
        if std::mem::take(&mut self.markers[i].before_own) && self.is_playing(holder) {
            return self.owed.extend(mine);
        }
        if !mine.is_empty() && self.is_playing(holder) && !self.is_near_right(i) {
            self.turn.extra = mine;
            return;
        }
        self.owed.extend(mine);
        self.pass_marker(i);
    }
    /// The next player to the left takes it. [CR 807.4c]
    fn pass_marker(&mut self, i: usize) {
        let n = self.players.len();
        let mut p = self.markers[i].holder;
        loop {
            p = PlayerId(((p.index() + 1) % n) as u8);
            if self.is_playing(p) {
                break;
            }
            self.turn_passes(p); // [CR 800.4k, 800.4m]
        }
        self.markers[i].holder = p;
    }

    /// These players have left the game: markers go on, or won't be needed any more.
    /// [CR 807.4c, 807.4e, 807.4f, 807.4g]
    pub(crate) fn leave_markers(&mut self, players: &[PlayerId]) {
        if self.markers.is_empty() || !self.players.iter().any(Player::is_playing) {
            return;
        }
        self.owed.retain(|e| !players.contains(&e.player));
        let left = self.players.iter().filter(|p| p.is_playing()).count();
        let too_many = self.markers_too_many(left);
        // The one next to each of them; those with the lowest numbers go first.
        let mut near: Vec<_> = players.iter().filter_map(|p| self.marker_to_right(*p)).collect();
        near.sort_unstable();
        for i in near.into_iter().take(too_many) {
            self.markers[i].removals += 1;
        }
        for i in 0..self.markers.len() {
            let m = &self.markers[i];
            if !m.going && !self.is_playing(m.holder) {
                self.pass_marker(i);
            }
        }
        while let Some(i) = (0..self.markers.len()).find(|i| {
            let m = &self.markers[*i];
            !m.going && m.removals > 0 && *i != self.at_marker
        }) {
            self.remove_marker(i);
        }
    }
    /// Whether a marker will be removed now that somebody has left the game. [CR 901.14b]
    pub(crate) fn takes_a_marker_along(&self) -> bool {
        let left = self.players.iter().filter(|p| p.is_playing()).count();
        !self.markers.is_empty() && self.markers_too_many(left) > 0
    }
    /// How many markers there are that so few players don't need, besides those that will be removed
    /// anyway. [CR 807.4e]
    fn markers_too_many(&self, left: usize) -> usize {
        let designated: usize = self.markers.iter().map(|m| m.removals as usize).sum();
        (self.markers.len() - designated).saturating_sub(markers_for(left))
    }
    /// If it was designated more than once, so is the next one to its right. [CR 807.4g]
    fn remove_marker(&mut self, i: usize) {
        if i == self.at_marker {
            self.change_turn();
        }
        let gone = self.markers.remove(i);
        if let Some(a) = &gone.away {
            self.planes_of_a_marker(a.turn.active);
        }
        if self.at_marker > i {
            self.at_marker -= 1;
        }
        if gone.removals > 1
            && let Some(next) = self.marker_to_right(gone.holder)
        {
            self.markers[next].removals += gone.removals - 1;
        }
    }

    /// The game goes on with the turn of the next marker, if there is another one.
    pub(crate) fn change_turn(&mut self) {
        let (from, n) = (self.at_marker, self.markers.len());
        let to = (from + 1) % n.max(1);
        if n < 2 {
            return;
        }
        let used = self.objects.iter().filter(|o| !o.used.is_empty()).map(|o| o.id);
        let used: Vec<_> = used.collect();
        let next = self.markers[to].away.take().expect("the game goes on with another one");
        let Away { turn, stack, frames, in_control, mut counts, used: used_there } = *next;
        for (c, p) in counts.iter_mut().zip(&mut self.players) {
            c.exchange(p);
        }
        let of = |g: &mut Game, o: ObjId| (o, std::mem::take(&mut g.objects.get_mut(o).used));
        let away = Away {
            turn: std::mem::replace(&mut self.turn, turn),
            stack: std::mem::replace(&mut self.stack, stack),
            frames: std::mem::replace(&mut self.frames, frames),
            in_control: std::mem::replace(&mut self.in_control, in_control),
            counts,
            used: used.into_iter().map(|o| of(self, o)).collect(),
        };
        for (o, times) in used_there {
            if self.present(o).is_some() {
                self.objects.get_mut(o).used = times;
            }
        }
        self.markers[from].away = Some(Box::new(away));
        self.at_marker = to;
        // Who had priority may have left the game.
        if let Some(Frame::Priority(f)) = self.frames.last()
            && !self.players[f.holder.index()].is_playing()
        {
            self.pass_on_priority();
        }
        self.objects.unsettle(); // Whose turn it is can matter to them.
    }
    /// Whether another turn goes on before anybody gets priority. Not while there may be a loop,
    /// which would never be found. [CR 807.4]
    pub(crate) fn yields(&self) -> bool {
        self.markers.len() > 1 && !self.may_be_loop()
    }

    /// Do this to each turn, the others as well.
    pub(crate) fn in_each_turn(&mut self, mut f: impl FnMut(&mut Turn)) {
        f(&mut self.turn);
        for a in self.markers.iter_mut().filter_map(|m| m.away.as_mut()) {
            f(&mut a.turn);
        }
    }
    /// Whether it is on the stack of another turn: nothing on this one can target it. [CR 807.5b]
    pub(crate) fn is_on_other_stack(&self, e: Entity) -> bool {
        e.object().is_some_and(|o| self.turns_away().any(|(_, a)| a.stack.contains(&o)))
    }
    /// It isn't on any stack any more.
    pub(crate) fn off_other_stacks(&mut self, id: ObjId) {
        for a in self.markers.iter_mut().filter_map(|m| m.away.as_mut()) {
            a.stack.retain(|o| *o != id);
        }
    }
    /// The turn begins. Whether something that has been gone since then can still matter in
    /// one of the others.
    pub(crate) fn needed_in_other_turns(&mut self) -> impl Fn(ObjId) -> bool + use<> {
        let gone = self.objects.iter().filter(|o| o.departed.is_some()).map(|o| o.id);
        let gone: Vec<_> = gone.collect();
        let here = self.at_marker;
        let others = self.markers.iter().enumerate().filter(|(i, m)| *i != here && m.going);
        let before: Vec<_> = others.map(|(_, m)| m.gone.clone()).collect();
        if let Some(m) = self.markers.get_mut(here) {
            m.gone = gone;
        }
        move |o| before.iter().any(|v| v.binary_search(&o).is_err())
    }
    /// The number of the last turn that has begun.
    pub(crate) fn last_number(&self) -> u32 {
        self.turns_away().map(|(_, a)| a.turn.number).fold(self.turn.number, u32::max)
    }
    /// Those who have to be asked before the others in this turn. [CR 101.4, 807.5a]
    pub(crate) fn first_with_say(&self) -> Option<PlayerId> {
        self.apnap().find(|p| self.has_say(*p)).or_else(|| self.apnap().next())
    }
    /// Those who don't get priority here have passed as it were. [CR 807.5a]
    pub(crate) fn without_say(&self) -> PlayerSet {
        let out = self.apnap().filter(|p| !self.has_say(*p));
        out.fold(PlayerSet::NONE, PlayerSet::and)
    }
}
