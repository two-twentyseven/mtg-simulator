//! Space sculptor and the sectors of the battlefield. CR 702.158, 704.5u.

use crate::{
    event::Event,
    keywords::Keyword,
    state::{Game, ObjKind},
    types::{CardType, ObjId, PlayerId, Sector},
};

impl Sector {
    pub const ALL: [Sector; 3] = [Sector::Alpha, Sector::Beta, Sector::Gamma];
}

impl Game {
    /// [CR 702.158a]
    fn sculpts(&self, o: ObjId) -> bool {
        self.chars(o).has(Keyword::SpaceSculptor)
    }
    /// The next creature that a player has to assign to a sector, other than those in `chosen`:
    /// first players who have no space sculptor do that, and then the others.
    /// [CR 702.158c, 704.5u]
    pub(crate) fn without_sector(&self, chosen: &[(ObjId, Sector)]) -> Option<(PlayerId, ObjId)> {
        let who = |o: &ObjId| self.obj(*o).controller;
        let sculptors: Vec<_> =
            self.battlefield.iter().filter(|o| self.sculpts(**o)).filter_map(who).collect();
        if sculptors.is_empty() {
            return None;
        }
        let (last, first): (Vec<_>, Vec<_>) = self.apnap().partition(|p| sculptors.contains(p));
        first.into_iter().chain(last).find_map(|p| {
            let open = |o: &&ObjId| {
                who(o) == Some(p)
                    && self.obj(**o).sector.is_none()
                    && self.chars(**o).is(CardType::Creature)
                    && chosen.iter().all(|(c, _)| c != *o)
            };
            Some((p, *self.battlefield.iter().find(open)?))
        })
    }
    /// The designations are gone once there is no space sculptor, nor an ability of one. [CR 702.158b]
    pub(crate) fn sectors_over(&self) -> Vec<Event> {
        let mut assigned =
            self.battlefield.iter().copied().filter(|o| self.obj(*o).sector.is_some()).peekable();
        if assigned.peek().is_none() {
            return vec![];
        }
        let ability = |o: &ObjId| match &self.obj(*o).kind {
            ObjKind::Ability(a) => self.sculpts(a.source),
            _ => false,
        };
        if self.battlefield.iter().any(|o| self.sculpts(*o)) || self.stack.iter().any(ability) {
            return vec![];
        }
        assigned.map(|obj| Event::Sector { obj, sector: None }).collect()
    }
}
