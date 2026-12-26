//! How far players can reach in a game with more than two of them: limited range of influence
//! and who can be attacked. CR 506.2a, 507.1, 801, 803.

use crate::{
    card::Ref,
    decision::{Choice, Kind, Reason},
    eval::Scope,
    event::Event,
    frame::Frame,
    state::{Attacks, Game, LossReason, PlayerSet},
    types::{Entity, ObjId, PlayerId},
};

/// The players no more than this many seats away from the nth of `n`, by their place among them.
/// [CR 801.2, 801.2b]
fn near(i: usize, n: usize, seats: usize) -> impl Iterator<Item = usize> {
    (0..n).filter(move |j| {
        let far = i.abs_diff(*j);
        far.min(n - far) <= seats
    })
}

impl Game {
    /// Whether this is within a player's range of influence. What nobody controls goes by its owner.
    /// [CR 801.2, 801.2b, 801.2d]
    pub(crate) fn in_range(&self, p: PlayerId, e: Entity) -> bool {
        let reach = self.player(p).reach;
        if reach == PlayerSet::ALL {
            return true;
        }
        match e {
            Entity::Player(q) => reach.contains(q),
            Entity::Object(o) => self.object(o).is_none_or(|o| {
                let protector = o.protector.is_some_and(|q| reach.contains(q));
                protector || reach.contains(o.controller.unwrap_or(o.owner))
            }),
        }
    }
    /// The same for something that an ability of `source`, or its effect, has to do with.
    pub(crate) fn reaches(&self, p: PlayerId, source: ObjId, e: Entity) -> bool {
        self.in_range(p, e) || self.reaches_all(source)
    }
    /// Whether some players are out of this one's range of influence, as the game goes.
    pub(crate) fn is_limited(&self, p: PlayerId) -> bool {
        self.player(p).reach != PlayerSet::ALL
    }

    /// Who is within whose range is settled as each turn begins. Those who have left the game have
    /// no seat any more, but others move closer only then. [CR 801.2a, 801.2c, 807.4h]
    pub(crate) fn settle_ranges(&mut self) {
        let ranges = &self.config.ranges;
        let Some(first) = ranges.first() else { return };
        let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
        let seats: Vec<_> = all.filter(|p| self.is_playing(*p)).collect();
        let mut reach = vec![];
        for (i, p) in seats.iter().enumerate() {
            let range = *ranges.get(p.index()).unwrap_or(first);
            let within = near(i, seats.len(), range.into());
            reach.push((*p, within.fold(PlayerSet::NONE, |set, j| set.and(seats[j]))));
        }
        for (p, reach) in reach {
            self.players[p.index()].reach = reach;
        }
        self.objects.unsettle();
    }

    /// The players who make a choice for an effect. If it is somebody who would have to be within
    /// range and nobody is, it is the closest of them to the left. [CR 801.5c]
    pub(crate) fn choosers(&self, who: &Ref, s: &Scope) -> Vec<PlayerId> {
        let near = self.ref_players(who, s);
        if !near.is_empty() || !self.is_limited(s.you) {
            return near;
        }
        let all = self.ref_players(who, &Scope { beyond: true, ..s.clone() });
        self.players_from(s.you).find(|p| all.contains(p)).into_iter().collect()
    }

    /// Whether this is damage that a spell or ability would deal to something out of reach of
    /// whoever controls its source. [CR 801.10, 801.13, 801.13a]
    pub(crate) fn is_out_of_reach(&self, e: &Event) -> bool {
        let Event::Damage { source, target, combat: false, .. } = e else { return false };
        let by = self.obj(*source);
        !self.reaches(by.controller.unwrap_or(by.owner), *source, *target)
    }

    /// The game is a draw for these players and for all within their range. The others go on.
    /// [CR 104.4e, 104.4f, 801.15, 801.16]
    pub(crate) fn drawn_for(&self, among: &[PlayerId]) -> Vec<Event> {
        if among.iter().all(|p| !self.is_limited(*p)) {
            return vec![Event::DrawGame];
        }
        let near = |p: &PlayerId| among.iter().any(|q| self.in_range(*q, (*p).into()));
        let out = self.apnap().filter(near);
        out.map(|player| Event::LoseGame { player, reason: LossReason::Drawn }).collect()
    }
    /// A player wins, or with limited range, the opponents within it lose. [CR 104.2b, 104.3h, 801.14]
    pub(crate) fn wins(&self, player: PlayerId) -> Vec<Event> {
        let win = Event::WinGame { player };
        if !self.is_limited(player) {
            return vec![win];
        }
        if self.cant_happen(&win) {
            return vec![];
        }
        let lose = self.opponents_of(player).filter(|q| self.in_range(player, (*q).into()));
        lose.map(|player| Event::LoseGame { player, reason: LossReason::Effect }).collect()
    }

    // ---- Whom to attack ----

    /// Whether the active player can attack this opponent at all.
    /// [CR 506.2, 506.2a, 801.3, 802.2, 803.1a, 803.1b]
    pub(crate) fn may_be_attacked(&self, p: PlayerId) -> bool {
        let active = self.turn.active;
        let seated = match self.config.attacks {
            Attacks::Several => true,
            Attacks::One => self.players.len() == 2 || self.turn.defending == Some(p),
            // Turns go to the left. [CR 103.8]
            Attacks::Left => self.next_player(active) == p,
            Attacks::Right => self.next_player(p) == active,
            // [CR 809.3c, 811.4]
            Attacks::Neighbors => self.are_neighbors(active, p),
        };
        self.are_opponents(active, p) && seated && self.in_range(active, p.into())
    }

    /// The active player chooses who will be the defending player, if that isn't everybody.
    /// [CR 506.2a, 507.1]
    pub(crate) fn step_defender(&mut self) {
        let active = self.turn.active;
        if self.config.attacks != Attacks::One || !self.is_playing(active) {
            return;
        }
        let near = |p: &PlayerId| self.in_range(active, (*p).into());
        let from: Vec<_> = self.opponents_of(active).filter(near).collect();
        let player = match self.take_choice() {
            Some(i) => Some(from[i]),
            None if from.len() > 1 => {
                self.frames.push(Frame::Defender);
                let options = from.into_iter().map(Choice::Player).collect();
                let kind = Kind::Choose { options, reverses: None };
                return self.ask(active, Reason::DefendingPlayer, kind);
            }
            None => from.first().copied(),
        };
        if let Some(player) = player {
            self.propose(vec![Event::Defending { player }]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::near;

    // [CR 801.2a#1, 801.2a#2, 801.2b]
    #[test]
    fn seats_away() {
        let all = |i, n, seats| near(i, n, seats).collect::<Vec<_>>();
        assert_eq!(all(0, 6, 1), [0, 1, 5]);
        assert_eq!(all(3, 6, 2), [1, 2, 3, 4, 5]);
        assert_eq!(all(1, 3, 1), [0, 1, 2]);
        assert_eq!(all(2, 5, 0), [2]);
    }
}
