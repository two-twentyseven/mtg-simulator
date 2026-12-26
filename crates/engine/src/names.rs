//! Names of cards (CR 201), and the Oracle card reference that players choose them from.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

use crate::{
    card::{CardDef, Filter, Other},
    dungeons::is_dungeon,
    eval::Scope,
    state::{Game, ObjKind, Object, Zone},
    types::{CardType, PlayerId, Supertype},
    view::{Chars, Layout},
};

/// All cards there are, as far as games are concerned. [CR 108.1]
#[derive(Clone, Default, Debug)]
pub struct Reference {
    cards: Arc<Vec<Arc<CardDef>>>,
    /// What each of them needs from here.
    needs: Arc<BTreeMap<Arc<str>, Needs>>,
    /// The dungeon cards among them. Each player owns one of each outside the game. [CR 309.2]
    pub(crate) dungeons: Arc<Vec<Arc<Chars>>>,
    /// The names that stand for others. [CR 201.3a]
    synonyms: Synonyms,
    /// The names of the nonlegendary creature cards among them, once a game has needed them.
    creatures: Arc<OnceLock<Arc<Names>>>,
}
/// Names of cards; of those that are interchangeable, always the same one.
pub(crate) type Names = BTreeSet<Arc<str>>;
/// Each name that is interchangeable with that of another card, and the one that counts for both.
/// [CR 201.3, 201.3a]
pub(crate) type Synonyms = Arc<BTreeMap<Arc<str>, Arc<str>>>;
fn add_synonym(all: &mut Synonyms, c: &CardDef) {
    if let Some(other) = &c.same_as {
        Arc::make_mut(all).insert(c.name.clone(), other.clone());
    }
}
/// What the text of a card needs to know about all cards.
#[derive(Clone, Copy, Debug)]
struct Needs {
    /// It has a player choose a card name or creates a token by the name of a card, or gives
    /// something that does.
    cards: bool,
    /// It gives the names of all nonlegendary creature cards.
    creatures: bool,
}
impl Needs {
    fn of(def: &CardDef) -> Needs {
        // Nothing else in a definition is written like this.
        let text = format!("{def:?}");
        let has = |all: &[&str]| all.iter().any(|x| text.contains(x));
        Needs {
            cards: has(&["CardNames(", "OfCard(", "CopyNamedCard", "HiddenAgenda"]),
            creatures: has(&["CreatureNames"]),
        }
    }
}

impl Reference {
    pub fn new(cards: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        Reference::default().and(cards)
    }
    /// With these as well.
    pub fn and(mut self, more: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        self.creatures = Arc::default();
        let (cards, known) = (Arc::make_mut(&mut self.cards), Arc::make_mut(&mut self.needs));
        for c in more {
            known.insert(c.name.clone(), Needs::of(&c));
            add_synonym(&mut self.synonyms, &c);
            if is_dungeon(&c) {
                Arc::make_mut(&mut self.dungeons).push(Arc::new(Chars::of_card(&c)));
            }
            cards.push(c);
        }
        self
    }
    /// Those of these cards as well.
    pub(crate) fn synonyms<'a>(&self, more: impl Iterator<Item = &'a Arc<CardDef>>) -> Synonyms {
        let mut all = self.synonyms.clone();
        more.for_each(|c| add_synonym(&mut all, c));
        all
    }
    /// The names of all nonlegendary creature cards, if one of these cards needs them. Without a
    /// reference, only of those among these cards. [CR 612.7]
    pub(crate) fn creature_names<'a>(
        &self,
        these: impl Iterator<Item = &'a Arc<CardDef>> + Clone,
    ) -> Arc<Names> {
        if !these.clone().any(|c| self.needs(c).creatures) {
            return Arc::default();
        }
        if self.cards.is_empty() {
            return Arc::new(creature_names(these));
        }
        self.creatures.get_or_init(|| Arc::new(creature_names(self.cards.iter()))).clone()
    }
    /// The cards, if one of these needs them.
    pub(crate) fn needed_by<'a>(
        &self,
        mut these: impl Iterator<Item = &'a Arc<CardDef>>,
    ) -> Option<Arc<Vec<Arc<CardDef>>>> {
        (!self.cards.is_empty() && these.any(|c| self.needs(c).cards)).then(|| self.cards.clone())
    }
    fn needs(&self, c: &CardDef) -> Needs {
        self.needs.get(&c.name).copied().unwrap_or_else(|| Needs::of(c))
    }
}

/// The names of a card, each with the characteristics that come with it. Only the halves of a split
/// card, and also what is in an inset frame or on another face.
/// [CR 201.4b, 201.4c, 201.4d, 201.4f, 709.4a, 710.5, 712.16, 716.5, 721.5, 723.5]
fn names_on(def: &CardDef) -> Vec<Arc<Chars>> {
    let c = Chars::of_card(def);
    // [CR 201.4e, 713.9]
    if let Some(Other::Meld { into, .. }) = def.other.as_deref() {
        let both = into.iter().map(|d| Arc::new(Chars::of_card(d)));
        return [Arc::new(c)].into_iter().chain(both).collect();
    }
    let Some(sides) = c.other.clone() else { return vec![Arc::new(c)] };
    match sides.layout {
        Layout::Split => sides.each.clone(),
        Layout::Room => sides.each[..2].to_vec(),
        Layout::Prototype => vec![Arc::new(c)],
        _ => [vec![Arc::new(c)], sides.each.clone()].concat(),
    }
}

/// Those of what is a creature and not legendary on these cards, also on their other faces.
/// [CR 612.7]
fn creature_names<'a>(cards: impl Iterator<Item = &'a Arc<CardDef>>) -> Names {
    let fits =
        |c: &Arc<Chars>| c.is(CardType::Creature) && !c.supertypes.contains(Supertype::Legendary);
    let all = cards.flat_map(|c| names_on(c)).filter(fits);
    all.map(|c| c.same_as.as_ref().unwrap_or(&c.name).clone()).collect()
}

/// The most of these objects, given by their names, no two of which have a name in common.
/// [CR 201.2b]
pub(crate) fn different(all: &[Vec<&str>]) -> i32 {
    // Those with a single name count once for each name. What has several is rare: try each of
    // them, with it and without it.
    let Some(i) = all.iter().position(|n| n.len() > 1) else {
        return all.iter().flatten().collect::<std::collections::BTreeSet<_>>().len() as i32;
    };
    let others = |without: &[&str]| {
        let kept = |(j, n): &(usize, &Vec<&str>)| *j != i && !n.iter().any(|m| without.contains(m));
        all.iter().enumerate().filter(kept).map(|(_, n)| n.clone()).collect::<Vec<_>>()
    };
    different(&others(&[])).max(1 + different(&others(&all[i])))
}

impl Game {
    /// Whether something is "named [name]". It doesn't matter which of several interchangeable names
    /// that is. [CR 201.2, 201.3a]
    pub(crate) fn has_name(&self, c: &Chars, name: &str) -> bool {
        c.is_named(name) || self.synonyms.get(name).is_some_and(|other| c.is_named(other))
    }
    /// What the Oracle card reference says about the card with this name. [CR 111.11]
    pub(crate) fn oracle(&self, name: &str) -> Option<Arc<Chars>> {
        let own = self.cards.iter().map(|c| &c.def);
        let all = self.reference.iter().flat_map(|all| all.iter()).chain(own);
        let mut faces = all.filter(|c| *c.name == *name).map(|c| Arc::new(Chars::of_card(c)));
        faces.next()
    }
    /// The names that `p` can choose if they have to be those of cards like this, and for each what
    /// has then been chosen: the same for interchangeable ones. [CR 201.4, 201.4a, 201.4g]
    ///
    /// Without a card reference, those of the cards that `p` owns: other names would tell them
    /// what their opponents play.
    pub(crate) fn card_names(
        &self,
        p: PlayerId,
        what: &[Filter],
        s: &Scope,
    ) -> Vec<(Arc<str>, Arc<str>)> {
        let own;
        let cards = match &self.reference {
            Some(all) => all,
            None => {
                let mine = self.cards.iter().filter(|c| c.owner == p);
                own = Arc::new(mine.map(|c| c.def.clone()).collect::<Vec<_>>());
                &own
            }
        };
        let mut look = self.clone();
        let mut fits = |c: &Arc<Chars>| {
            what.is_empty() || {
                let id = look.new_id();
                let kind = ObjKind::Copy(c.clone());
                look.objects.insert(Object::new(id, kind, Zone::Exile, p, 0));
                look.has_qualities(id.into(), what, s)
            }
        };
        let all = cards.iter().flat_map(|c| names_on(c)).filter(|c| fits(c));
        let mut all: Vec<_> =
            all.map(|c| (c.name.clone(), c.same_as.as_ref().unwrap_or(&c.name).clone())).collect();
        all.sort();
        all.dedup();
        all
    }
}
