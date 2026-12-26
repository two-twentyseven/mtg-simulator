//! Stickers. CR 123.

use crate::{
    card::{Ability, Effect, Modify, Value},
    decision::{Choice, Kind, Reason},
    eval::Scope,
    event::Event,
    state::{Game, Object, Zone},
    types::{CardType, CounterKind, Entity, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    sync::{Arc, LazyLock},
};

/// How many tickets a player has. [CR 107.17]
pub(crate) static TICKET: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("ticket"));

/// The stickers on one of the inserts. [CR 123.2]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickerSheet {
    pub name: Arc<str>,
    /// The name stickers.
    pub names: Vec<Arc<str>>,
    /// How many art stickers there are. What they show doesn't matter. [CR 123.9]
    pub arts: usize,
    /// The ticket cost of each ability sticker, and its abilities.
    pub abilities: Vec<(u32, Vec<Ability>)>,
    /// The ticket cost, power, and toughness of the others.
    pub sizes: Vec<(u32, i32, i32)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum StickerKind {
    Name,
    Ability,
    PowerToughness,
    Art,
}

/// A sticker that a player has access to. [CR 123.1, 123.2c]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Sticker {
    /// The name of its sheet.
    pub sheet: Arc<str>,
    pub what: Printed,
    /// [CR 107.17a, 123.3c]
    pub cost: u32,
}
/// What is on it.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Printed {
    Name(Arc<str>),
    Ability(Vec<Ability>),
    PowerToughness(i32, i32),
    Art,
}
impl Printed {
    pub fn kind(&self) -> StickerKind {
        match self {
            Printed::Name(_) => StickerKind::Name,
            Printed::Ability(_) => StickerKind::Ability,
            Printed::PowerToughness(..) => StickerKind::PowerToughness,
            Printed::Art => StickerKind::Art,
        }
    }
}
impl StickerSheet {
    pub fn stickers(&self) -> Vec<Arc<Sticker>> {
        let names = self.names.iter().map(|n| (0, Printed::Name(n.clone())));
        let arts = std::iter::repeat_n((0, Printed::Art), self.arts);
        let abilities = self.abilities.iter().map(|(n, a)| (*n, Printed::Ability(a.clone())));
        let sizes = self.sizes.iter().map(|(n, p, t)| (*n, Printed::PowerToughness(*p, *t)));
        names
            .chain(arts)
            .chain(abilities)
            .chain(sizes)
            .map(|(cost, what)| Arc::new(Sticker { sheet: self.name.clone(), what, cost }))
            .collect()
    }
}

/// A sticker on an object, whose owner has it. [CR 123.3b]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Stuck {
    /// Which of the stickers its owner has access to. [CR 123.3a]
    pub sticker: usize,
    /// When it was put there. If the object got a timestamp since then, that counts.
    /// [CR 613.7k]
    pub(crate) timestamp: u64,
    /// After how many words of the name a name sticker is. [CR 123.6b, 123.6c]
    pub after: usize,
}

/// How far an instruction to put a sticker on something is.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) enum Sticking {
    /// Which sticker to put on this.
    Which(ObjId),
    /// Where in its name.
    Where(ObjId, usize),
}
pub(crate) enum Next {
    Done(Option<(ObjId, usize, usize)>),
    Ask(PlayerId, Reason, Kind, Option<Sticking>),
}

/// The words of a name. A blank line isn't one, nor is what is written between two names.
/// [CR 123.6a, 709.4a]
pub(crate) fn words(name: &str) -> usize {
    name.split(' ').filter(|w| is_word(w)).count()
}
fn is_word(w: &str) -> bool {
    !w.is_empty() && w != "//" && w.chars().any(|c| c != '_')
}
/// With this added after so many of its words, or at the end if it has fewer. A blank line there is
/// where it is written. [CR 123.6, 123.6b, 123.6c]
pub(crate) fn add_word(name: &str, word: &str, after: usize) -> String {
    let mut all: Vec<&str> = name.split(' ').filter(|w| !w.is_empty()).collect();
    let nth = all.iter().enumerate().filter(|(_, w)| is_word(w)).map(|(i, _)| i + 1);
    let at = match after {
        0 => 0,
        n => nth.take(n).last().unwrap_or(0),
    };
    let at = if words(name) < after { all.len() } else { at };
    if all.get(at).is_some_and(|w| !is_word(w)) {
        all[at] = word;
    } else {
        all.insert(at, word);
    }
    all.join(" ")
}

impl Game {
    /// One of the stickers on an object.
    pub(crate) fn sticker(&self, o: &Object, s: &Stuck) -> &Arc<Sticker> {
        &self.player(o.owner).stickers[s.sticker]
    }
    /// What is on the stickers on an object, also if it has left.
    pub(crate) fn stickers_on(&self, id: ObjId) -> impl Iterator<Item = &Arc<Sticker>> {
        let o = self.obj(id);
        o.stickers.iter().map(|s| self.sticker(o, s))
    }
    /// The object that this sticker is on. [CR 123.3]
    pub fn stuck_on(&self, p: PlayerId, sticker: usize) -> Option<ObjId> {
        let mut theirs = self.objects.iter().filter(|o| o.owner == p && o.is_there());
        theirs.find(|o| o.stickers.iter().any(|s| s.sticker == sticker)).map(|o| o.id)
    }
    /// The effects of the stickers on an object, with their timestamps.
    // [CR 123.6, 123.7, 123.8, 612.9, 613.7k]
    pub(crate) fn sticker_effects(&self, o: &Object) -> Vec<(usize, u64, Modify)> {
        let effect = |s: &Stuck| match &self.sticker(o, s).what {
            Printed::Name(word) => Some(Modify::AddWord { word: word.clone(), after: s.after }),
            Printed::Ability(a) => Some(Modify::Gain(a.clone())),
            Printed::PowerToughness(p, t) => {
                let c = self.chars(o.id);
                let fits =
                    c.is(CardType::Creature) || o.zone != Zone::Battlefield && c.is_a("Vehicle");
                let value = |n: &i32| Some(Value::N(*n));
                fits.then(|| Modify::Base { power: value(p), toughness: value(t) })
            }
            Printed::Art => None,
        };
        let all = o.stickers.iter();
        all.filter_map(|s| Some((s.sticker, s.timestamp.max(o.timestamp), effect(s)?))).collect()
    }

    /// Put stickers from one of a player's sheets that aren't in use on something they own.
    /// Without an answer to a question it is asked again; see `Game::sample`.
    /// [CR 123.3, 123.3b, 123.3c, 123.3d, 123.6b]
    pub(crate) fn step_sticker(&mut self, e: &Effect, doing: Option<Sticking>, s: &Scope) -> Next {
        let Effect::PutSticker { on, kinds, optional, free, from, .. } = e else {
            unreachable!("only for this")
        };
        let you = s.you;
        let used = self.stickers_in_use(you);
        let there: Option<Vec<usize>> = from.as_ref().map(|from| {
            let theirs = self.ref_objects(from, s).into_iter().map(|o| self.obj(o));
            let theirs = theirs.filter(|o| o.owner == you && o.is_there());
            theirs.flat_map(|o| &o.stickers).map(|s| s.sticker).collect()
        });
        let tickets = self.player(you).counters.get(&*TICKET).copied().unwrap_or(0);
        let free = free.as_ref().map(|v| self.value(v, s, None).max(0) as u32);
        let mine = self.player(you).stickers.iter().enumerate();
        let mine = mine.filter(|(i, x)| {
            let can = match &there {
                Some(there) => there.contains(i),
                None => !used.contains(i) && free.map_or(x.cost <= tickets, |n| x.cost <= n),
            };
            can && (kinds.is_empty() || kinds.contains(&x.what.kind()))
        });
        let mine: Vec<usize> = mine.map(|(i, _)| i).collect();
        let mut on = self.ref_objects(on, s);
        on.retain(|o| self.obj(*o).owner == you);
        let with = match doing {
            _ if mine.is_empty() || on.is_empty() => return Next::Done(None),
            Some(doing) => doing,
            None => match self.take_objects() {
                Some(v) if v.is_empty() => return Next::Done(None),
                Some(v) => Sticking::Which(v[0]),
                None if on.len() == 1 && !optional => Sticking::Which(on[0]),
                None => {
                    let from = on.into_iter().map(Entity::Object).collect();
                    let min = usize::from(!optional);
                    let kind = Kind::Select { from, min, max: 1, ordered: false };
                    return Next::Ask(you, Reason::StickerOn, kind, None);
                }
            },
        };
        let (obj, sticker) = match with {
            Sticking::Which(obj) => match self.take_choice() {
                Some(n) => (obj, mine[n]),
                None if mine.len() == 1 => (obj, mine[0]),
                None => {
                    let options = mine.into_iter().map(Choice::Sticker).collect();
                    let kind = Kind::Choose { options, reverses: None };
                    return Next::Ask(you, Reason::WhichSticker, kind, Some(with));
                }
            },
            Sticking::Where(obj, sticker) => (obj, sticker),
        };
        let words = self::words(&self.chars(obj).name) as u32;
        let is_name = self.player(you).stickers[sticker].what.kind() == StickerKind::Name;
        if !is_name || words == 0 {
            return Next::Done(Some((obj, sticker, 0)));
        }
        match self.take_number() {
            Some(n) => Next::Done(Some((obj, sticker, n as usize))),
            None => {
                let o = self.obj(obj);
                let (by, kind) = (o.controller.unwrap_or(you), Kind::Number { min: 0, max: words });
                Next::Ask(by, Reason::WhereInName, kind, Some(Sticking::Where(obj, sticker)))
            }
        }
    }
    /// Those that are on objects this player owns, also in a game this one is a part of.
    fn stickers_in_use(&self, p: PlayerId) -> BTreeSet<usize> {
        let theirs = self.objects.iter().filter(|o| o.owner == p && o.is_there());
        let mut all: BTreeSet<_> = theirs.flat_map(|o| &o.stickers).map(|s| s.sticker).collect();
        if let Some(main) = &self.main {
            all.extend(main.game.stickers_in_use(p));
        }
        all
    }
    /// The events for that. [CR 107.17a, 123.3c]
    pub(crate) fn put_sticker(
        &self,
        e: &Effect,
        by: PlayerId,
        on: (ObjId, usize, usize),
    ) -> Vec<Event> {
        let (obj, sticker, after) = on;
        let Effect::PutSticker { free, from, .. } = e else { unreachable!("only for this") };
        let paid = free.is_some() || from.is_some();
        let count = if paid { 0 } else { self.player(by).stickers[sticker].cost };
        let kind = TICKET.clone();
        let paid = Event::RemoveCounters { from: Entity::Player(by), kind, count, by: Some(by) };
        let put = Event::PutSticker { obj, sticker, after, by };
        [paid].into_iter().filter(|_| count > 0).chain([put]).collect()
    }
    /// Its owner puts a sticker on this. The last one put there has the latest timestamp.
    /// [CR 123.3, 613.7k]
    pub(crate) fn stick(&mut self, obj: ObjId, sticker: usize, after: usize) {
        let timestamp = self.clock;
        if self.obj(obj).is_there() {
            if let Some(before) = self.stuck_on(self.obj(obj).owner, sticker) {
                self.objects.get_mut(before).stickers.retain(|s| s.sticker != sticker);
            }
            self.objects.get_mut(obj).stickers.push(Stuck { sticker, timestamp, after });
        }
    }

    /// How often these letters are on the name stickers on it, whatever their case.
    /// [CR 123.6d]
    pub(crate) fn letters_on(&self, id: ObjId, letters: &str) -> i32 {
        let all = self.stickers_on(id).filter_map(|s| match &s.what {
            Printed::Name(word) => Some(word.to_lowercase()),
            _ => None,
        });
        all.map(|w| w.chars().filter(|c| letters.contains(*c)).count() as i32).sum()
    }
    /// The number of different vowels on this one, if it is a name sticker. [CR 123.6e]
    pub(crate) fn unique_vowels(&self, of: PlayerId, sticker: usize) -> i32 {
        let Some(Printed::Name(word)) = self.player(of).stickers.get(sticker).map(|s| &s.what)
        else {
            return 0;
        };
        let word = word.to_lowercase();
        "aeiouy".chars().filter(|c| word.contains(*c)).count() as i32
    }
    /// The total power and toughness of the stickers on it: what is printed on them.
    /// [CR 123.8a]
    pub(crate) fn sticker_size(&self, id: ObjId) -> (i32, i32) {
        let sizes = self.stickers_on(id).filter_map(|s| match s.what {
            Printed::PowerToughness(p, t) => Some((p, t)),
            _ => None,
        });
        sizes.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
    /// The abilities on ability stickers on it, whether or not it has them. [CR 123.7a]
    pub(crate) fn sticker_abilities(&self, id: ObjId) -> Vec<Ability> {
        let all = self.stickers_on(id).filter_map(|s| match &s.what {
            Printed::Ability(a) => Some(a.clone()),
            _ => None,
        });
        all.flatten().collect()
    }

    /// A permanent of several cards with stickers on it is about to go to another public zone, and
    /// its owner has yet to choose which of these keeps them. [CR 123.5c]
    pub(crate) fn who_keeps_stickers(
        &self,
        events: &[Event],
    ) -> Option<(PlayerId, ObjId, Vec<ObjId>)> {
        events.iter().find_map(|e| {
            let Event::Move(m) = e else { return None };
            let o = self.present(m.obj)?;
            let parts: Vec<_> = self.parts(o).into_iter().map(|p| p.was).collect();
            let asks = !o.stickers.is_empty() && !m.to.is_hidden() && m.stickers_to.is_none();
            (asks && parts.len() > 1).then_some((o.owner, m.obj, parts))
        })
    }
    /// Three of the sheets, at random if there are more. [CR 103.2d, 123.2a, 123.2b]
    pub(crate) fn choose_sheets(&mut self, p: PlayerId, mut sheets: Vec<Arc<StickerSheet>>) {
        while sheets.len() > 3 {
            sheets.remove(self.rng.below(sheets.len()));
        }
        self.players[p.index()].stickers = sheets.iter().flat_map(|s| s.stickers()).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // [CR 123.6a, 123.6b, 123.6c]
    #[test]
    fn words_in_names() {
        assert_eq!(words("It That Betrays"), 3);
        assert_eq!((words("Wolf in _____ Clothing"), words("_____-o-saurus")), (3, 1));
        assert_eq!((words(""), words("Bottomless Pool // Locker Room")), (0, 4));
        let add = |n| add_word("Bear Cub", "Dark", n);
        assert_eq!([add(0), add(1), add(2)], ["Dark Bear Cub", "Bear Dark Cub", "Bear Cub Dark"]);
        assert_eq!(add(5), "Bear Cub Dark");
        assert_eq!(add_word("", "Dark", 0), "Dark");
        assert_eq!(add_word("Wolf in _____ Clothing", "Hot Dog", 2), "Wolf in Hot Dog Clothing");
        assert_eq!(add_word("_____ Goblin", "Dark", 0), "Dark Goblin");
        assert_eq!(add_word("_____ Goblin", "Dark", 1), "_____ Goblin Dark");
    }
}
