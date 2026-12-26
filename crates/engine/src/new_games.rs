//! Restarting the game, and subgames. CR 728, 730.
//!
//! While a subgame is played, it takes the place of the main game, which is kept inside it. Both
//! have the same table of cards, each of which has an object in only one of them.

use serde::{Deserialize, Serialize};

use crate::{
    card::Slot,
    decision::{Kind, Reason},
    event::{Event, MoveCause, simple_move},
    frame::{Frame, Setup},
    planes::PlanarDecks,
    resolve::Run,
    state::{Card, Departed, Game, GameResult, ObjKind, Object, PlayerSet, Zone},
    types::{CardId, CardType, Entity, ObjId, PlayerId},
};

/// A game that waits for a subgame to end.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct MainGame {
    pub(crate) game: Game,
    /// Where the effect that goes on afterwards finds who has won.
    winners: Slot,
}

impl Game {
    /// This game, the main game if it is a subgame, that one's if it is one too, and so on.
    pub fn with_main_games(&self) -> impl Iterator<Item = &Game> {
        std::iter::successors(Some(self), |g| g.main.as_ref().map(|m| &m.game))
    }
    /// The cards in this game or outside it, with the objects they are or are part of.
    pub(crate) fn cards_there(&self) -> Vec<(CardId, &Object)> {
        let there = self.objects.iter().filter(|o| o.departed.is_none() && o.in_main.is_none());
        let mut out: Vec<_> = there
            .flat_map(|o| {
                let kinds: Vec<_> = match &o.kind {
                    ObjKind::Merged(_) => self.parts(o).into_iter().map(|p| p.kind).collect(),
                    kind => vec![kind.clone()],
                };
                kinds.into_iter().filter_map(move |k| match k {
                    ObjKind::Card(c) => Some((c, o)),
                    _ => None,
                })
            })
            .collect();
        out.sort_by_key(|(c, _)| *c);
        out
    }
    /// Another game with the same players and rules, in which nothing has happened yet.
    fn another(&mut self) -> Game {
        let mut g = Game::empty(self.config.clone(), self.players.len());
        g.cards = self.cards.clone();
        g.reference = self.reference.clone();
        g.dungeons = self.dungeons.clone();
        g.synonyms = self.synonyms.clone();
        g.creature_names = self.creature_names.clone();
        // Everybody keeps the sheets they have. [CR 123.2c]
        for (new, old) in g.players.iter_mut().zip(&self.players) {
            new.stickers.clone_from(&old.stickers);
            new.notes.clone_from(&old.notes);
            (new.lost, new.left) = (old.lost, old.left.clone()); // Those who have left stay away.
        }
        g.carry_on(self);
        g
    }
    /// What isn't about either game: randomness, the log, and which numbers have been used.
    fn carry_on(&mut self, from: &mut Game) {
        self.rng = from.rng.clone();
        self.shufflers = from.shufflers.clone();
        self.next_obj = from.next_obj;
        self.clock = from.clock;
        self.decisions = from.decisions;
        self.log = std::mem::take(&mut from.log);
    }
    /// A new object for this card, in its owner's library or outside the game.
    fn put_card(&mut self, card: CardId, zone: Zone) -> ObjId {
        let id = self.new_id();
        let owner = self.card(card).owner;
        // [CR 108.3a]
        let one = zone == Zone::Planes && self.config.planechase == Some(PlanarDecks::One);
        let owner = self.planar_controller().filter(|_| one).unwrap_or(owner);
        let known_by = match zone {
            Zone::Outside => PlayerSet::one(owner),
            Zone::Command => PlayerSet::ALL,
            _ => PlayerSet::NONE,
        };
        let kind = ObjKind::Card(card);
        let commands = zone == Zone::Command && self.stays_in_command_zone(&kind);
        let controller = commands.then_some(owner);
        // Names are chosen anew. [CR 702.106a]
        let face_down = self.agenda_down(&self.card(card).printed).filter(|_| commands);
        let known_by = if face_down.is_some() { PlayerSet::one(owner) } else { known_by };
        let object = Object::new(id, kind, zone, owner, self.clock);
        self.objects.insert(Object { known_by, controller, face_down, ..object });
        self.zone_mut(zone, owner).push(id);
        id
    }

    /// The game ends and a new one begins, with all cards but those in `kept`, which stay in
    /// exile. `f` goes on just before the first turn.
    /// [CR 728.1, 728.1a, 728.2, 728.4, 728.5, 728.6, 801.17]
    pub(crate) fn restart(&mut self, by: PlayerId, kept: &[ObjId], f: Box<Run>) {
        self.record_restart();
        let mut g = self.another();
        g.history = std::mem::take(&mut self.history);
        g.main = self.main.take();
        let stays =
            |o: &Object| o.zone == Zone::Outside || o.zone == Zone::Exile && kept.contains(&o.id);
        for o in self.objects.iter().filter(|o| o.id != Object::RULES) {
            let mut o = o.clone();
            // The effect can still refer to what there was.
            if o.departed.is_none() && !stays(&o) {
                let chars = self.chars_arc(o.id);
                o.departed = Some(Departed {
                    chars,
                    became: None,
                    also: vec![],
                    followed: false,
                    modified: false,
                });
            }
            g.objects.insert(o);
        }
        let there = |o: &&ObjId| self.present(**o).is_some_and(&stays);
        g.exile = self.exile.iter().filter(there).copied().collect();
        for (new, old) in g.players.iter_mut().zip(&self.players) {
            new.outside.clone_from(&old.outside);
        }
        for (card, _) in self.cards_there().into_iter().filter(|(_, o)| !stays(o)) {
            let zone = self.deck_of(card);
            g.put_card(card, zone);
        }
        g.set_starting_life();
        g.turn.active = by;
        g.frames = vec![Frame::Turn, Frame::Run(f), Frame::Setup(Setup::Companions(0))];
        g.apply_layers();
        *self = g;
    }

    /// A subgame begins, with the cards in the libraries. Those outside the main game are outside
    /// it as well. [CR 730.1, 730.2, 730.4, 730.6]
    pub(crate) fn begin_subgame(&mut self, winners: Slot) {
        let mut g = self.another();
        // Supplementary decks go along, and cards of them that lie face up don't. [CR 730.2a]
        // Commanders and vanguards do, from the command zone. [CR 730.2b, 730.2c]
        let is_vanguard = |k: &ObjKind| match k {
            ObjKind::Card(c) => self.card(*c).printed.is(CardType::Vanguard),
            _ => false,
        };
        let goes = |o: &Object| match o.zone {
            Zone::Library | Zone::Outside | Zone::Attractions | Zone::Schemes | Zone::Planes => {
                true
            }
            Zone::Command => self.leads(&o.kind) || is_vanguard(&o.kind),
            _ => false,
        };
        let cards = self.cards_there().into_iter().filter(|(_, o)| goes(o));
        let cards: Vec<_> = cards.map(|(c, o)| (c, o.id, o.zone)).collect();
        for (card, id, zone) in cards {
            self.ceases(id);
            g.put_card(card, zone);
        }
        // The other cards of this game are outside the subgame too, if their owners can tell
        // which they are. [CR 730.4]
        let here = self.objects.iter().filter(|o| o.departed.is_none());
        for o in here {
            let (ObjKind::Card(card), id) = (&o.kind, o.in_main.unwrap_or(o.id)) else { continue };
            let hidden = o.zone.is_hidden() || o.face_down.is_some();
            let known_by = if hidden { o.known_by } else { PlayerSet::ALL };
            if known_by.contains(o.owner) {
                g.put_card(*card, Zone::Outside);
                let new = *g.player(o.owner).outside.last().expect("just put there");
                let new = g.objects.get_mut(new);
                (new.known_by, new.in_main) = (known_by, Some(id));
            }
        }
        g.set_starting_life();
        let there: Vec<_> = g.players_from(PlayerId(0)).collect();
        let first = there[g.rng.below(there.len())];
        g.turn.active = g.config.only_archenemy().filter(|p| there.contains(p)).unwrap_or(first);
        g.frames = vec![Frame::Setup(Setup::Companions(0))];
        g.apply_layers();
        let game = std::mem::replace(self, g);
        self.main = Some(Box::new(MainGame { game, winners }));
    }

    /// A card that was this object in a main game has been brought into the subgame. What
    /// triggers on that waits until the main game goes on. [CR 730.4a]
    pub(crate) fn leaves_main_game(&mut self, obj: ObjId) {
        let Some(mut main) = self.main.take() else { return };
        let mut outer = Some(&mut *main);
        while let Some(m) = outer {
            let g = &mut m.game;
            (g.next_obj, g.clock) = (self.next_obj, self.clock);
            let same = |o: &&Object| o.departed.is_none() && o.in_main == Some(obj);
            let shown = g.objects.iter().find(same).map(|o| o.id);
            if let Some(o) = shown {
                g.ceases(o);
            }
            if g.present(obj).is_some() {
                g.commit(vec![simple_move(obj, Zone::Outside, MoveCause::Effect)]);
                let new = g.obj(obj).departed.as_ref().and_then(|d| d.became);
                g.ceases(new.expect("a card is always something"));
            }
            (self.next_obj, self.clock) = (g.next_obj, g.clock);
            self.log.append(&mut g.log);
            outer = g.main.as_deref_mut();
        }
        self.main = Some(main);
    }

    /// The main game goes on. The cards of the subgame, wherever they were in it, go into the
    /// libraries, which are shuffled. [CR 730.1b, 730.4b, 730.5]
    pub(crate) fn end_subgame(&mut self) {
        let main = self.main.take().expect("this is a subgame");
        let MainGame { mut game, winners } = *main;
        // They may have other owners now. [CR 407.3]
        game.cards = self.cards.clone();
        // Also those of players who have left only the subgame.
        let away = self.players.iter().zip(&game.players).filter(|(_, p)| p.left.is_none());
        let away = away.filter_map(|(p, _)| p.left.as_ref()).flat_map(|l| l.cards.clone());
        let there = self.cards_there().into_iter().map(|(c, o)| (c, o.zone));
        let mut leaders = vec![];
        for (card, zone) in there.chain(away).collect::<Vec<_>>() {
            // [CR 730.5a, 730.5c]
            let zone = match zone {
                Zone::Outside => zone,
                Zone::Command if self.card(card).leads.is_some() => zone,
                // One that was put there in the subgame. [CR 315.3]
                _ if self.card(card).printed.is(CardType::Conspiracy) => Zone::Outside,
                _ => self.deck_of(card),
            };
            // The numbers used in the subgame aren't used again.
            game.next_obj = game.next_obj.max(self.next_obj);
            let Card { leads, owner, .. } = self.card(card);
            // It may be put into the command zone instead. It is there until that is settled.
            // [CR 903.9b]
            let may_stay = zone == Zone::Library
                && leads.is_some()
                && game.config.commander.is_some()
                && game.is_playing(*owner);
            if may_stay {
                leaders.push(game.put_card(card, Zone::Command));
            } else {
                game.put_card(card, zone);
            }
        }
        self.next_obj = self.next_obj.max(game.next_obj);
        game.carry_on(self);
        // A companion that is still outside. [CR 702.139a]
        for i in 0..game.players.len() {
            let Some(old) = game.players[i].companion else { continue };
            let is_it = |o: &&ObjId| game.obj(**o).kind == game.obj(old).kind;
            let now = game.players[i].outside.iter().find(is_it).copied();
            game.players[i].companion = now;
            game.show(now.as_slice(), PlayerSet::ALL);
        }
        let won = match self.result.take() {
            Some(GameResult::Win(p)) => vec![Entity::Player(p)],
            Some(GameResult::TeamWin(all)) => all.into_iter().map(Entity::Player).collect(),
            Some(GameResult::Aborted(why)) => {
                game.result = Some(GameResult::Aborted(why));
                vec![]
            }
            _ => vec![],
        };
        if let Some(Frame::Run(f)) = game.frames.last_mut() {
            f.store(winners, won);
        }
        *self = game;
        self.apply_layers();
        self.frames.push(Frame::HomeFromSubgame(leaders));
    }
    /// Which of these commanders stay in the command zone instead of being put into the library,
    /// as their owners like. Then everything is shuffled. [CR 730.5, 903.9b]
    pub(crate) fn step_home_from_subgame(&mut self, mut left: Vec<ObjId>) {
        let Some(first) = left.first() else {
            return self.propose(self.shuffle_all());
        };
        let owner = self.obj(*first).owner;
        let (theirs, others) = left.iter().partition::<Vec<_>, _>(|o| self.obj(**o).owner == owner);
        if let Some(stay) = self.take_objects() {
            for obj in theirs.into_iter().filter(|o| !stay.contains(o)) {
                self.zone_mut(Zone::Command, owner).retain(|o| *o != obj);
                self.zone_mut(Zone::Library, owner).push(obj);
                let o = self.objects.get_mut(obj);
                (o.zone, o.controller, o.known_by) = (Zone::Library, None, PlayerSet::NONE);
            }
            left = others;
            self.frames.push(Frame::HomeFromSubgame(left));
        } else {
            let max = theirs.len();
            let from = theirs.into_iter().map(Entity::Object).collect();
            self.frames.push(Frame::HomeFromSubgame(left));
            let kind = Kind::Select { from, min: 0, max, ordered: false };
            self.ask(owner, Reason::CommandZone, kind);
        }
    }
    /// The deck that a card begins the game in, or the command zone for one that begins there.
    /// Commanders are put into the command zone from their deck, unless they have stayed in exile.
    /// [CR 728.5a, 730.5a, 730.5b]
    fn deck_of(&self, card: CardId) -> Zone {
        let def = &self.card(card).def;
        if def.is_attraction() {
            Zone::Attractions
        } else if def.types.contains(CardType::Scheme) {
            Zone::Schemes
        } else if def.types.contains(CardType::Plane) || def.types.contains(CardType::Phenomenon) {
            Zone::Planes
        } else if def.stays_in_command_zone() {
            Zone::Command
        } else {
            Zone::Library
        }
    }
    /// All players shuffle their decks. [CR 103.3, 103.3a, 718.2]
    pub(crate) fn shuffle_all(&self) -> Vec<Event> {
        let shuffle = |player| Event::Shuffle { player, except: vec![], under: vec![] };
        let decks = [Zone::Attractions, Zone::Schemes];
        let decks = self.apnap().flat_map(|p| decks.map(|z| (p, z)));
        let supplementary = decks.filter(|(p, z)| !self.zone(*z, *p).is_empty());
        let supplementary = supplementary.map(|(player, zone)| Event::ShuffleDeck { player, zone });
        let supplementary = supplementary.chain(self.shuffle_planes());
        self.apnap().map(shuffle).chain(supplementary).collect()
    }
}
