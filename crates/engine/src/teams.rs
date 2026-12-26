//! Teams: who is on whose side, and what that changes. CR 102.3, 102.4, 804, 805, 808 to 811.

use crate::{
    card::{Ability, Activated, Modify},
    decision::{Choice, Kind, Reason},
    game::Deck,
    state::*,
    types::{CounterKind, Entity, ObjId, POISON, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock},
};

/// For each team, the seats of its players that have nobody of the same team to their right. A team
/// that sits together has one. Seat 0 is to the left of the last one.
fn right_ends(teams: &[u8]) -> BTreeMap<u8, Vec<usize>> {
    let mut out: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (i, team) in teams.iter().enumerate() {
        let ends = out.entry(*team).or_default();
        if teams[(i + teams.len() - 1) % teams.len()] != *team {
            ends.push(i);
        }
    }
    out
}

/// How far a range has to reach from a seat for this many of `those` to be in it.
fn reaching(seat: usize, those: &[usize], many: usize, seats: usize) -> u8 {
    let mut far: Vec<_> =
        those.iter().map(|s| seat.abs_diff(*s)).map(|d| d.min(seats - d)).collect();
    far.sort();
    far[many - 1] as u8
}

/// How the usual variants with teams are played.
impl Config {
    /// Each team sits together, in the order of the seats. Any number of opponents can
    /// be attacked, creatures aren't deployed, and nothing limits the range of influence.
    /// [CR 808.1, 808.2, 808.3, 808.3a, 808.3b]
    pub fn team_vs_team(sizes: &[usize]) -> Config {
        let teams = sizes.iter().enumerate().flat_map(|(t, n)| vec![t as u8; *n]).collect();
        Config { teams, ..Config::default() }
    }
    /// Teams with an emperor in the middle, who can deploy creatures. The ranges of influence reach
    /// just far enough for a general to have one general of another team in it, and for an
    /// emperor to have two. [CR 809.1, 809.2, 809.3, 809.3a, 809.3b, 809.3c, 809.6, 809.6a]
    pub fn emperor(teams: usize, size: usize) -> Config {
        let team = Config::team_vs_team(&vec![size; teams]);
        let seats = teams * size;
        let is_emperor = |s: &usize| s % size == size / 2;
        let range = |s: usize| {
            let against = |o: &usize| o / size != s / size && !is_emperor(o);
            let generals: Vec<_> = (0..seats).filter(against).collect();
            reaching(s, &generals, if is_emperor(&s) { 2 } else { 1 }, seats)
        };
        Config {
            emperors: true,
            deploy_creatures: true,
            attacks: Attacks::Neighbors,
            ranges: (0..seats).map(range).collect(),
            ..team
        }
    }
    /// Nobody sits next to a teammate, and one can only attack those one sits next to.
    /// [CR 811.1, 811.2, 811.2a, 811.2b, 811.2c, 811.3, 811.4]
    pub fn alternating_teams(teams: usize, size: usize) -> Config {
        Config {
            teams: (0..teams * size).map(|s| (s % teams) as u8).collect(),
            attacks: Attacks::Neighbors,
            ranges: vec![2],
            ..Config::default()
        }
    }
    /// Two teams that share their turns, their life totals, and their poison counters.
    /// [CR 810.1, 810.2, 810.3, 810.4, 810.7, 810.11]
    pub fn two_headed_giant(size: usize) -> Config {
        Config { shared_turns: true, shared_life: true, ..Config::team_vs_team(&[size; 2]) }
    }
    /// How many players each team has beyond two, if teams share their life totals.
    /// [CR 810.11]
    pub(crate) fn more_heads(&self) -> i32 {
        let first = self.teams.iter().filter(|t| **t == self.teams[0]).count() as i32;
        (first - 2).max(0)
    }
    /// Whether the players of a team do. They don't against an archenemy. [CR 810.10, 904.13c]
    pub(crate) fn shares_poison(&self) -> bool {
        self.shared_life && self.archenemies.is_empty()
    }
    /// How many poison counters it takes to lose. [CR 104.3d, 704.5c, 704.6b, 810.8d, 810.11]
    pub(crate) fn deadly_poison(&self) -> u32 {
        if self.shares_poison() { 15 + 5 * self.more_heads() as u32 } else { 10 }
    }

    /// Whether these teams can play like this.
    pub(crate) fn check_teams(&self, players: usize) -> Result<(), String> {
        if self.teams.is_empty() {
            return match (self.emperors, self.deploy_creatures) {
                _ if self.shared_turns || self.shared_life => {
                    Err("only teams share turns or life totals".into())
                }
                (true, _) => Err("only teams have emperors".into()),
                // [CR 804.1, 806.2c, 807.2c]
                (_, true) => Err("creatures can only be deployed to teammates".into()),
                _ => Ok(()),
            };
        }
        if self.teams.len() != players {
            return Err(format!("teams for {} players, not {players}", self.teams.len()));
        }
        let ends = right_ends(&self.teams);
        if ends.len() < 2 {
            return Err("a game needs at least two teams".into());
        }
        // [CR 805.1, 805.10a]
        if self.shared_turns {
            if ends.values().any(|e| e.len() != 1) {
                return Err("teams that share their turns sit together".into());
            }
            if self.attacks != Attacks::Several {
                return Err("teams that share their turns can attack any opponents".into());
            }
        }
        if self.shared_life && self.archenemies.is_empty() {
            let size = |t: &u8| self.teams.iter().filter(|x| *x == t).count();
            if ends.keys().any(|t| size(t) != size(&self.teams[0])) {
                return Err("teams that share their life totals have the same size".into());
            }
        }
        if self.emperors {
            let size = |t: &u8| self.teams.iter().filter(|x| *x == t).count();
            let first = size(&self.teams[0]);
            // [CR 809.2, 809.6]
            if ends.keys().any(|t| size(t) != first) || first < 3 {
                return Err("teams with emperors have the same size, at least three".into());
            }
            if ends.values().any(|e| e.len() != 1) {
                return Err("teams with emperors sit together".into());
            }
        }
        Ok(())
    }
    pub(crate) fn team_of(&self, p: PlayerId) -> Option<u8> {
        self.teams.get(p.index()).copied()
    }
    /// The teams that sit together, each with the player in its middle, or to the left of that if
    /// it has an even number of players. [CR 808.4, 809.2]
    pub(crate) fn middles(&self) -> Vec<PlayerId> {
        let n = self.teams.len();
        let middle = |(t, ends): (&u8, &Vec<usize>)| {
            let [first] = ends[..] else { return None };
            let size = self.teams.iter().filter(|x| *x == t).count();
            Some(PlayerId(((first + size / 2) % n) as u8))
        };
        right_ends(&self.teams).iter().filter_map(middle).collect()
    }
}

/// Whether it is settled which player of a team does something next.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum TeamOrder {
    #[default]
    Open,
    /// The team is asked.
    Asked,
    Settled,
}

impl Game {
    /// [CR 102.2, 102.3]
    pub(crate) fn are_opponents(&self, a: PlayerId, b: PlayerId) -> bool {
        a != b && (self.config.teams.is_empty() || self.config.team_of(a) != self.config.team_of(b))
    }
    /// [CR 102.3]
    pub(crate) fn are_teammates(&self, a: PlayerId, b: PlayerId) -> bool {
        a != b && !self.are_opponents(a, b)
    }
    /// In turn order. [CR 101.4]
    pub(crate) fn opponents_of(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + use<'_> {
        self.apnap().filter(move |q| self.are_opponents(p, *q))
    }
    /// "Your team": a player and their teammates. [CR 102.4]
    pub(crate) fn team(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + use<'_> {
        self.apnap().filter(move |q| !self.are_opponents(p, *q))
    }
    /// [CR 809.2]
    pub(crate) fn is_emperor(&self, p: PlayerId) -> bool {
        self.config.emperors && self.config.middles().contains(&p)
    }

    // ---- Sharing turns ----

    /// Whether these players have their turns together, or are the same. [CR 805.4]
    pub(crate) fn same_side(&self, p: PlayerId, q: PlayerId) -> bool {
        p == q || self.config.shared_turns && !self.are_opponents(p, q)
    }
    /// Whether it is this player's turn, perhaps together with their team. [CR 102.1, 805.4a]
    pub fn is_active(&self, p: PlayerId) -> bool {
        self.same_side(p, self.turn.active)
    }
    /// A player and those who share their turns, in the order of their seats. Whenever they could
    /// do things in any order they like, they do them in this one. [CR 805.4, 805.6]
    pub(crate) fn side(&self, p: PlayerId) -> Vec<PlayerId> {
        if !self.config.shared_turns {
            return vec![p];
        }
        let team = self.config.team_of(p).expect("everybody has one");
        let first = right_ends(&self.config.teams)[&team][0];
        let all = self.players_from(PlayerId(first as u8));
        all.filter(|q| self.same_side(p, *q)).collect()
    }
    /// The primary player of a team that shares its turns, or else the player. [CR 805.2]
    pub(crate) fn primary(&self, p: PlayerId) -> PlayerId {
        self.side(p).first().copied().unwrap_or(p)
    }
    /// Whose turn it is. [CR 102.1, 805.4a]
    pub(crate) fn active_players(&self) -> Vec<PlayerId> {
        self.side(self.turn.active)
    }
    /// The first of these players whose turn it is.
    pub(crate) fn active_among(&self, who: &[PlayerId]) -> Option<PlayerId> {
        self.active_players().into_iter().find(|p| who.contains(p))
    }
    /// In games with more than two players nobody skips the first draw step, except for the first of
    /// two teams with shared life totals. [CR 103.8a, 103.8b, 103.8c, 800.7, 810.6]
    pub(crate) fn skip_first_draw(&mut self) {
        // Those who play against an archenemy share life totals, but that is all.
        // [CR 904.13a, 904.13b]
        let heads = self.config.shared_life && self.config.archenemies.is_empty();
        let skips_one = self.players.len() == 2 || heads;
        if self.turn.number == 1 && skips_one {
            self.turn.queue.retain(|s| s.step != Step::Draw);
        }
    }
    /// Who had the first turn if this player has turn `number`, and everybody has had a turn when it
    /// was theirs.
    pub(crate) fn first_before(&self, active: PlayerId, number: u32) -> PlayerId {
        let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
        let mut takers: Vec<_> = all.map(|p| self.side(p)[0]).collect();
        takers.sort();
        takers.dedup();
        let at = takers.iter().position(|p| *p == self.side(active)[0]).unwrap_or(0);
        let back = (number as usize).saturating_sub(1) % takers.len();
        takers[(at + takers.len() - back) % takers.len()]
    }
    /// Settle which of these players, who are in turn order, does something first, and move them to
    /// the front. If several of the first one's team have something to choose, the team says who.
    /// An error is what to ask whom before trying again. [CR 805.3a, 805.6]
    pub(crate) fn settle_first(
        &mut self,
        left: &mut [PlayerId],
        order: &mut TeamOrder,
        chooses: impl Fn(&Game, PlayerId) -> bool,
    ) -> Result<(), (PlayerId, Vec<Choice>)> {
        let Some(&first) = left.first().filter(|_| *order != TeamOrder::Settled) else {
            return Ok(());
        };
        let of_team = |i: &usize| self.same_side(first, left[*i]) && chooses(self, left[*i]);
        let team: Vec<_> = (0..left.len()).filter(of_team).collect();
        if team.len() > 1 {
            let answer = if *order == TeamOrder::Asked { self.take_choice() } else { None };
            let Some(i) = answer else {
                *order = TeamOrder::Asked;
                let options = team.iter().map(|i| Choice::Player(left[*i])).collect();
                return Err((self.primary(first), options));
            };
            left[..=team[i]].rotate_right(1);
        }
        *order = TeamOrder::Settled;
        Ok(())
    }
    /// Which of a team does something first.
    pub(crate) fn ask_team(&mut self, asked: PlayerId, options: Vec<Choice>) {
        self.ask(asked, Reason::TeamOrder, Kind::Choose { options, reverses: None });
    }
    /// The seat whose turn comes after the last one that wasn't extra. [CR 500.7, 805.4]
    pub(crate) fn next_regular(&self) -> PlayerId {
        let (here, n) = (self.turn.regular, self.players.len());
        let mut seats = (1..n).map(|i| PlayerId(((here.index() + i) % n) as u8));
        seats.find(|q| !self.same_side(here, *q)).unwrap_or(here)
    }
    /// Who gets priority once this player has passed: first the rest of their team, and then the
    /// next one. Nobody, if everybody has passed. [CR 117.3d, 805.5, 805.5b]
    pub(crate) fn next_to_act(&self, after: PlayerId, passed: PlayerSet) -> Option<PlayerId> {
        let left: Vec<_> = self.players_from(after).filter(|q| !passed.contains(*q)).collect();
        let same = left.iter().find(|q| self.same_side(after, **q));
        same.or(left.first()).copied()
    }

    // ---- Sharing life totals and poison counters ----

    /// Those who have the same life total and poison counters as this player, who is one of them.
    /// Each of them has the total of the team. [CR 810.4, 810.9, 810.9a, 810.10]
    pub(crate) fn sharers(&self, p: PlayerId) -> Vec<PlayerId> {
        if !self.config.shared_life {
            return vec![p];
        }
        let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
        all.filter(|q| !self.are_opponents(p, *q)).collect()
    }
    /// Everybody who has the counters of this kind that this one has. [CR 810.10, 810.10d]
    pub(crate) fn sharing(&self, on: Entity, kind: &CounterKind) -> Vec<Entity> {
        match on {
            Entity::Player(p) if *kind == *POISON && self.config.shares_poison() => {
                self.sharers(p).into_iter().map(Entity::Player).collect()
            }
            _ => vec![on],
        }
    }
    /// These players, those of each team that shares a life total together.
    pub(crate) fn pools(&self, who: &[PlayerId]) -> Vec<Vec<PlayerId>> {
        let mut out: Vec<Vec<PlayerId>> = vec![];
        for p in who {
            let same = |v: &&mut Vec<PlayerId>| self.sharers(*p).contains(&v[0]);
            match out.iter_mut().find(same) {
                Some(v) => v.push(*p),
                None => out.push(vec![*p]),
            }
        }
        out
    }

    /// The game is won by this player, and by everybody on their team, even those who had lost
    /// it. [CR 104.2a, 104.2c, 104.2d, 809.5a]
    pub(crate) fn won_by(&self, p: PlayerId) -> GameResult {
        match self.config.team_of(p) {
            None => GameResult::Win(p),
            Some(_) => {
                let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
                GameResult::TeamWin(all.filter(|q| !self.are_opponents(p, *q)).collect())
            }
        }
    }
    /// An emperor's team loses with them, or it is a draw for all of them. A team that shares a life
    /// total loses together. [CR 104.3i, 104.4h, 809.5, 809.5b, 809.5c, 810.8, 810.8a, 810.8b]
    pub(crate) fn falls_with(
        &self,
        p: PlayerId,
        reason: LossReason,
    ) -> Vec<(PlayerId, LossReason)> {
        let reason = match reason {
            _ if !self.is_emperor(p) && !self.config.shared_life => return vec![],
            LossReason::Drawn => reason,
            _ if self.config.shared_life => LossReason::Teammate,
            _ => LossReason::Emperor,
        };
        self.team(p).filter(|q| *q != p).map(|q| (q, reason)).collect()
    }

    /// Who may look at a player's hand at any time: themselves and their teammates, but not those
    /// who sit apart from them. [CR 808.5, 809.7, 810.5, 811.5]
    pub(crate) fn hand_seen_by(&self, owner: PlayerId) -> PlayerSet {
        let own = PlayerSet::one(owner);
        if self.config.teams.is_empty() {
            return own;
        }
        let apart = self.config.middles().is_empty();
        let near = |q: &PlayerId| self.are_neighbors(owner, *q);
        let team = self.team(owner).filter(|q| *q != owner && (!apart || near(q)));
        team.fold(own, PlayerSet::and)
    }
    /// Of the players still in the game. [CR 809.3c, 811.4]
    pub(crate) fn are_neighbors(&self, a: PlayerId, b: PlayerId) -> bool {
        self.next_player(a) == b || self.next_player(b) == a
    }
    /// Those who may look at each other's hands do. [CR 811.5]
    pub(crate) fn share_hands(&mut self) {
        if self.config.teams.is_empty() {
            return;
        }
        for p in self.apnap().collect::<Vec<_>>() {
            let (hand, to) = (self.player(p).hand.clone(), self.hand_seen_by(p));
            self.show(&hand, to);
        }
    }

    /// The creatures with an ability because of the deploy creatures option. [CR 804.2]
    pub(crate) fn deployable(&self) -> Vec<ObjId> {
        if !self.config.deploy_creatures {
            return vec![];
        }
        let there = self.battlefield.iter().copied();
        there.filter(|o| self.chars(*o).is(crate::types::CardType::Creature)).collect()
    }
    /// "{T}: Target teammate gains control of this creature. Activate only as a sorcery."
    /// [CR 804.2]
    pub(crate) fn deploying() -> Arc<Vec<Modify>> {
        static ABILITY: LazyLock<Arc<Vec<Modify>>> = LazyLock::new(|| {
            let read = ron::from_str::<Activated>(
                "(cost: [Tap], sorcery_speed: true, body: (
                    targets: [(what: [Teammate])],
                    effects: [Lasting(what: This, does: [Control(Target(0))], until: Forever)],
                ))",
            );
            let ability = Ability::Activated(Arc::new(read.expect("valid")));
            Arc::new(vec![Modify::Gain(vec![ability])])
        });
        ABILITY.clone()
    }

    /// Who might answer for a player who has left: any other player, but another opponent for an
    /// opponent if there is one. [CR 800.4g]
    pub(crate) fn stand_ins(&self, you: PlayerId, of: PlayerId) -> Vec<PlayerId> {
        let others: Vec<_> = self.players_from(you).filter(|q| *q != you).collect();
        let against = |q: &PlayerId| self.are_opponents(you, *q);
        if self.are_opponents(you, of) && others.iter().any(against) {
            return others.into_iter().filter(against).collect();
        }
        if others.is_empty() { vec![you] } else { others }
    }
    /// Whether it is controlled by, owned by, or is an opponent of this player, wherever it is.
    /// [CR 700.13]
    pub(crate) fn is_against(&self, p: PlayerId, e: &Entity) -> bool {
        match e {
            Entity::Player(q) => self.are_opponents(p, *q),
            Entity::Object(o) => {
                let o = self.obj(*o);
                match o.zone {
                    Zone::Battlefield | Zone::Stack => {
                        o.controller.is_some_and(|q| self.are_opponents(p, q))
                    }
                    Zone::Graveyard => self.are_opponents(p, o.owner),
                    _ => false,
                }
            }
        }
    }
}

/// All cards of these decks as one, for a team that shares its card pool.
pub(crate) fn together(decks: &[Deck]) -> Deck {
    let mut all = Deck::default();
    for d in decks {
        all.main.extend(d.main.iter().cloned());
        all.sideboard.extend(d.sideboard.iter().cloned());
        all.attractions.extend(d.attractions.iter().cloned());
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    // [CR 809.3a, 809.6a, 809.6a#1]
    #[test]
    fn ranges_of_emperors_and_generals() {
        assert_eq!(Config::emperor(2, 3).ranges, [1, 2, 1, 1, 2, 1]);
        // The example goes around the table the other way.
        assert_eq!(Config::emperor(2, 4).ranges, [1, 2, 3, 1, 1, 2, 3, 1]);
        assert_eq!(Config::emperor(2, 5).ranges, [1, 2, 3, 2, 1, 1, 2, 3, 2, 1]);
        assert_eq!(Config::emperor(3, 3).ranges, [1, 2, 1, 1, 2, 1, 1, 2, 1]);
    }

    // [CR 808.4, 809.4]
    #[test]
    fn the_middle_of_a_team() {
        let middles = |sizes: &[usize]| {
            let all = Config::team_vs_team(sizes).middles();
            all.into_iter().map(|p| p.0).collect::<Vec<_>>()
        };
        assert_eq!(middles(&[3, 3]), [1, 4]);
        assert_eq!(middles(&[2, 4]), [1, 4]);
        let around = Config { teams: vec![0, 1, 1, 0, 0], ..Config::default() };
        assert_eq!(around.middles(), [PlayerId(4), PlayerId(2)]);
        assert!(Config::alternating_teams(2, 2).middles().is_empty());
    }
}
