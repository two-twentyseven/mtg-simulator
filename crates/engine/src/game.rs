//! Creating games and driving them.

use crate::stickers::StickerSheet;
use crate::{
    Shared,
    card::{CardDef, Keyword, Other},
    commanders::{Leader, LeaderId, color_identity},
    decision::{Answer, Decision},
    drafts::DraftNote,
    dungeons::is_dungeon,
    event::Event,
    face_down::{as_cast, has_morph},
    frame::{Frame, Setup},
    names::Reference,
    rng::Rng,
    state::*,
    types::{
        CardId, CardType, Color, Counters, DEFENSE, Designations, Entity, LOYALTY, ObjId, POISON,
        PlayerId,
    },
    view::Chars,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Random streams. Each player's shuffles have their own, so changing one deck
/// does not disturb anything else that is random.
const STREAM_GAME: u64 = 0;
const STREAM_SHUFFLE: u64 = 1;
/// For the random part of a hand in a position. Agents have those from 1 << 32 on.
const STREAM_HAND: u64 = 1 << 16;

/// A card starting somewhere other than a shuffled library.
#[derive(Clone, Debug)]
pub struct Placement {
    pub player: PlayerId,
    pub zone: Zone,
    pub card: Arc<CardDef>,
    pub tapped: bool,
    /// Came under its controller's control this turn. [CR 302.6]
    pub sick: bool,
    pub damage: u32,
    /// On the battlefield. A planeswalker or battle has its printed loyalty or defense
    /// unless this says otherwise.
    pub counters: Counters,
    /// On the battlefield, as if cast face down, or manifested. [CR 708.2]
    pub face_down: Option<PlacedFaceDown>,
    /// On the battlefield, with its back face up.
    pub transformed: bool,
    /// What an Aura on the battlefield is attached to. [CR 303.4]
    pub on: Option<PlacedOn>,
    /// It is a commander, with the color chosen for it if it needs one. [CR 903.3]
    pub leads: Option<Leads>,
}
/// See `Leader::color`.
#[derive(Clone, Copy, Debug)]
pub struct Leads(pub Option<Color>);

/// How something was put face down.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PlacedFaceDown {
    /// With the morph or disguise ability of the card.
    Cast,
    Manifested,
    /// [CR 701.58a]
    Cloaked,
}

/// What a placed Aura enchants, or what a placed Equipment is attached to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PlacedOn {
    Player(PlayerId),
    /// Something placed earlier, by its position among everything placed.
    Placed(usize),
}

impl Placement {
    pub fn new(player: PlayerId, zone: Zone, card: Arc<CardDef>) -> Self {
        Placement {
            player,
            zone,
            card,
            tapped: false,
            sick: false,
            damage: 0,
            counters: Counters::new(),
            face_down: None,
            transformed: false,
            on: None,
            leads: None,
        }
    }
}

/// The cards a player brings. [CR 100.2, 100.4]
#[derive(Clone, Debug, Default)]
pub struct Deck {
    pub main: Vec<Arc<CardDef>>,
    /// Outside the game, for effects that bring such cards in.
    pub sideboard: Vec<Arc<CardDef>>,
    /// The supplementary deck of Attraction cards, for players who have one. [CR 718.2]
    pub attractions: Vec<Arc<CardDef>>,
    /// The scheme deck of an archenemy. [CR 904.3]
    pub schemes: Vec<Arc<CardDef>>,
    /// The planar deck, or a part of the one that everybody uses. [CR 901.3, 901.15a]
    pub planes: Vec<Arc<CardDef>>,
    /// Their vanguard card. [CR 902.3]
    pub vanguard: Option<Arc<CardDef>>,
    /// Sticker sheets. Of more than three, three are chosen at random. [CR 103.2d, 123.2a, 123.2b]
    pub stickers: Vec<Arc<StickerSheet>>,
    /// What was noted during the draft that the cards are from. [CR 905.2b]
    pub notes: Vec<DraftNote>,
    /// Cards of the deck besides those of `main` that are its commanders. [CR 903.3, 702.124a]
    pub commanders: Vec<Leader>,
}

impl From<Vec<Arc<CardDef>>> for Deck {
    fn from(main: Vec<Arc<CardDef>>) -> Self {
        Deck { main, ..Deck::default() }
    }
}

/// Describes how a game starts: from decks, or from an arbitrary position.
#[derive(Clone, Debug)]
pub struct GameBuilder {
    config: Config,
    decks: Vec<Deck>,
    placed: Vec<Placement>,
    life: Vec<Option<i32>>,
    counters: Vec<Counters>,
    position: Option<(PlayerId, Step, u32)>,
    keep_library_order: bool,
    random_hand: Vec<usize>,
    lands_played: Vec<u32>,
    reference: Reference,
}

/// As many as `PlayerSet` can hold.
pub const MOST_PLAYERS: usize = 16;

impl GameBuilder {
    pub fn new(config: Config, players: usize) -> Self {
        GameBuilder {
            config,
            decks: vec![Deck::default(); players],
            placed: vec![],
            life: vec![None; players],
            counters: vec![Counters::new(); players],
            position: None,
            keep_library_order: false,
            random_hand: vec![0; players],
            lands_played: vec![0; players],
            reference: Reference::default(),
        }
    }
    /// All cards there are, for effects that let players choose the name of a card. Without
    /// it, they choose among those of the cards they own. The dungeon cards among them are those
    /// that each player can venture into. [CR 201.4, 309.2]
    pub fn reference(mut self, all: Reference) -> Self {
        self.reference = all;
        self
    }
    /// Everything that the players bring, instead of what they had so far.
    pub fn decks(mut self, decks: Vec<Deck>) -> Self {
        self.decks = decks;
        self
    }
    /// Cards that start in a player's library.
    pub fn deck(mut self, p: PlayerId, cards: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        self.decks[p.index()].main.extend(cards);
        self
    }
    /// Cards that the player has outside the game. [CR 100.4, 400.11a]
    pub fn sideboard(mut self, p: PlayerId, cards: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        self.decks[p.index()].sideboard.extend(cards);
        self
    }
    /// A supplementary deck of Attraction cards. [CR 100.2d, 718.2]
    pub fn attractions(
        mut self,
        p: PlayerId,
        cards: impl IntoIterator<Item = Arc<CardDef>>,
    ) -> Self {
        self.decks[p.index()].attractions.extend(cards);
        self
    }
    /// The scheme deck of an archenemy. [CR 904.3]
    pub fn schemes(mut self, p: PlayerId, cards: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        self.decks[p.index()].schemes.extend(cards);
        self
    }
    /// A planar deck. [CR 901.3]
    pub fn planes(mut self, p: PlayerId, cards: impl IntoIterator<Item = Arc<CardDef>>) -> Self {
        self.decks[p.index()].planes.extend(cards);
        self
    }
    /// [CR 902.3]
    pub fn vanguard(mut self, p: PlayerId, card: Arc<CardDef>) -> Self {
        self.decks[p.index()].vanguard = Some(card);
        self
    }
    /// What they noted while they drafted. [CR 905.2b]
    pub fn notes(mut self, p: PlayerId, notes: impl IntoIterator<Item = DraftNote>) -> Self {
        self.decks[p.index()].notes.extend(notes);
        self
    }
    /// Sticker sheets, of which three are chosen at random if there are more. [CR 123.2a]
    pub fn stickers(
        mut self,
        p: PlayerId,
        sheets: impl IntoIterator<Item = Arc<StickerSheet>>,
    ) -> Self {
        self.decks[p.index()].stickers.extend(sheets);
        self
    }
    /// A commander of their deck. When starting from a position, it is in the command zone.
    /// [CR 903.3]
    pub fn commander(mut self, p: PlayerId, leader: Leader) -> Self {
        self.decks[p.index()].commanders.push(leader);
        self
    }
    pub fn place(mut self, placement: Placement) -> Self {
        self.placed.push(placement);
        self
    }
    pub fn life(mut self, p: PlayerId, life: i32) -> Self {
        self.life[p.index()] = Some(life);
        self
    }
    /// Poison, energy, and so on.
    pub fn counters(mut self, p: PlayerId, counters: Counters) -> Self {
        self.counters[p.index()] = counters;
        self
    }
    /// Start in the middle of a game, at the beginning of a step, instead of with
    /// shuffling and opening hands. `turn` is the turn number (at least 1).
    pub fn start_at(mut self, active: PlayerId, step: Step, turn: u32) -> Self {
        self.position = Some((active, step, turn.max(1)));
        self
    }
    /// For positions: decks are given top card first and are not shuffled.
    pub fn keep_library_order(mut self) -> Self {
        self.keep_library_order = true;
        self
    }

    /// For positions: the player has this many random cards of their library in hand, besides those
    /// that are placed there. Which ones depends on the seed of the game.
    pub fn random_hand(mut self, p: PlayerId, cards: usize) -> Self {
        self.random_hand[p.index()] = cards;
        self
    }
    /// For positions: how many lands the player has already played in this turn. [CR 305.2]
    pub fn lands_played(mut self, p: PlayerId, lands: u32) -> Self {
        self.lands_played[p.index()] = lands;
        self
    }

    pub fn build(self) -> Result<Game, String> {
        let n = self.decks.len();
        if !(2..=MOST_PLAYERS).contains(&n) {
            return Err(format!("a game has 2 to {MOST_PLAYERS} players, not {n}"));
        }
        self.config.check_teams(n)?;
        self.config.check_markers()?;
        self.config.check_archenemies(n)?;
        self.config.check_planes(&self.decks, self.position.is_none())?;
        let some = |v: &[usize]| v.iter().any(|n| *n > 0);
        if self.position.is_none() && (!self.placed.is_empty() || some(&self.random_hand)) {
            return Err("cards can only be placed when starting from a position".into());
        }
        let brought = self.decks.iter().flat_map(|d| d.main.iter().chain(&d.sideboard));
        if let Some(c) = self
            .decks
            .iter()
            .flat_map(|d| d.main.iter().chain(&d.sideboard))
            .find(|c| is_dungeon(c))
        {
            return Err(format!("{} can't be in a deck or a sideboard", c.name));
        }
        // [CR 108.5, 718.2]
        let brought_in = |d: &Deck| [&d.main[..], &d.sideboard].concat();
        if let Some(c) = self.decks.iter().flat_map(brought_in).find(|c| c.is_attraction()) {
            return Err(format!("{} can only be in an Attraction deck", c.name));
        }
        let supplementary = self.decks.iter().flat_map(|d| &d.attractions);
        let casual =
            self.decks.iter().flat_map(|d| d.schemes.iter().chain(&d.planes).chain(&d.vanguard));
        if let Some(c) = supplementary.clone().find(|c| !c.is_attraction()) {
            return Err(format!("{} can't be in an Attraction deck", c.name));
        }
        // [CR 108.5, 315.1, 315.3, 902.3, 904.3]
        for (i, d) in self.decks.iter().enumerate() {
            let is = |c: &CardDef, t| c.types.contains(t);
            let conspiracy = |c: &Arc<CardDef>| is(c, CardType::Conspiracy);
            let odd = |c: &&Arc<CardDef>| c.stays_in_command_zone();
            let side = d.sideboard.iter().filter(|c| !conspiracy(c));
            if let Some(c) = d.main.iter().chain(side).find(odd) {
                return Err(format!("{} can't be in a deck", c.name));
            }
            if let Some(c) = d.vanguard.iter().find(|c| !is(c, CardType::Vanguard)) {
                return Err(format!("{} isn't a vanguard", c.name));
            }
            if let Some(c) = d.schemes.iter().find(|c| !is(c, CardType::Scheme)) {
                return Err(format!("{} can't be in a scheme deck", c.name));
            }
            if !d.schemes.is_empty() && !self.config.archenemies.contains(&PlayerId(i as u8)) {
                return Err("only an archenemy has a scheme deck".into());
            }
        }
        // [CR 903.3, 702.124g]
        for d in self.decks.iter().filter(|d| !d.commanders.is_empty()) {
            if self.config.commander.is_none() {
                return Err("there are commanders only in Commander games".into());
            }
            if d.commanders.len() > 2 {
                return Err("a deck can't have more than two commanders".into());
            }
        }
        let leaders = self.decks.iter().flat_map(|d| d.commanders.iter().map(|l| &l.card));
        let dungeons = self.reference.dungeons.clone();
        let all = brought
            .chain(leaders)
            .chain(supplementary)
            .chain(casual)
            .chain(self.placed.iter().map(|p| &p.card));
        // [CR 407.3]
        if let Some(c) = all.clone().find(|c| !self.config.ante && c.is_for_ante()) {
            return Err(format!("{} is only for games that are played for ante", c.name));
        }
        let synonyms = self.reference.synonyms(all.clone());
        let creature_names = self.reference.creature_names(all.clone());
        let reference = self.reference.needed_by(all);
        let mut counters = self.counters;
        // Controlled since 1 < turn began 2 < came in this turn 3.
        let (settled, began, recent) = (1, 2, 3);
        let mut g = Game::empty(Arc::new(self.config), n);
        g.clock = recent;
        g.reference = reference;
        g.dungeons = dungeons;
        g.synonyms = synonyms;
        g.creature_names = creature_names;
        // What one player of a team has that shares it, they all have. [CR 810.4, 810.10]
        let pools: Vec<_> = (0..n).map(|i| g.sharers(PlayerId(i as u8))).collect();
        let poisoned = |p: &PlayerId| counters[p.index()].get(&*POISON).copied();
        let poison: Vec<_> = pools.iter().map(|v| v.iter().find_map(poisoned)).collect();
        for (i, p) in g.players.iter_mut().enumerate() {
            let life = pools[i].iter().find_map(|p| self.life[p.index()]);
            p.life = life.unwrap_or(p.life);
            p.counters = std::mem::take(&mut counters[i]);
            p.counters.extend(poison[i].map(|k| (POISON.clone(), k)));
            p.lands_played = self.lands_played[i];
            if self.position.is_some() {
                (p.turn_began, p.upkeep_began) = (began, began);
            }
        }
        let mut cards: Vec<Card> = vec![];
        let mut placed: Vec<ObjId> = vec![];
        let mut add = |g: &mut Game, p: Placement, placed: &[ObjId]| {
            let back = p.card.other.as_deref().filter(|_| p.transformed).and_then(|o| match o {
                Other::Back(d) | Other::Modal(d) => Some(d),
                _ => None,
            });
            if p.transformed && (back.is_none() || p.zone != Zone::Battlefield) {
                return Err(format!("{} can't be transformed there", p.card.name));
            }
            let types = back.unwrap_or(&p.card).types;
            if p.zone == Zone::Battlefield && p.face_down.is_none() && !types.is_permanent() {
                return Err(format!("{} can't be on the battlefield", p.card.name));
            }
            let is = |t| p.card.types.contains(t);
            let nowhere = match p.zone {
                Zone::Schemes => !is(CardType::Scheme),
                Zone::Planes => !is(CardType::Plane) && !is(CardType::Phenomenon),
                Zone::Command if p.card.stays_in_command_zone() => false,
                Zone::Outside if is(CardType::Conspiracy) => false,
                _ if p.card.stays_in_command_zone() => true,
                Zone::Stack => true,
                Zone::Library | Zone::Hand | Zone::Graveyard | Zone::Outside => {
                    p.card.is_attraction()
                }
                Zone::Command if p.leads.is_some() => false,
                Zone::Command | Zone::Attractions => !p.card.is_attraction(),
                Zone::Ante => !g.config.ante,
                Zone::Battlefield | Zone::Exile => false,
            };
            if nowhere {
                return Err(format!("can't start a card in {:?}", p.zone));
            }
            let on_battlefield = p.zone == Zone::Battlefield;
            let commands = p.card.stays_in_command_zone() && p.zone == Zone::Command;
            let printed = [(&LOYALTY, p.card.loyalty), (&DEFENSE, p.card.defense)];
            let card = CardId(cards.len() as u32);
            let mut card_now = Card::new(p.card, p.player, p.zone == Zone::Outside);
            if g.config.commander.is_some() {
                let before = cards.iter().filter(|c| c.leads.is_some() && c.owner == p.player);
                card_now.leads = p.leads.map(|_| LeaderId::new(p.player, before.count()));
                card_now.color = p.leads.and_then(|l| l.0);
                card_now.identity = color_identity(&card_now.def);
                card_now.identity.extend(card_now.color);
            }
            cards.push(card_now);
            g.next_obj += 1;
            let id = ObjId(g.next_obj);
            let mut counters = if on_battlefield { p.counters } else { Counters::new() };
            // [CR 306.5b, 310.4b]
            for (kind, n) in printed {
                if let Some(n) = n.filter(|_| on_battlefield) {
                    counters.entry((*kind).clone()).or_insert(n as u32);
                }
            }
            let attached = match p.on.filter(|_| on_battlefield) {
                None => None,
                Some(PlacedOn::Player(p)) if p.index() < n => Some(Entity::Player(p)),
                Some(PlacedOn::Player(p)) => return Err(format!("no player {}", p.0)),
                Some(PlacedOn::Placed(i)) => {
                    Some(Entity::Object(*placed.get(i).ok_or("attached to something not placed")?))
                }
            };
            let as_manifested =
                |c: Chars| FaceDown { chars: Arc::new(c), cast: false, manifested: true };
            let face_down = p.face_down.filter(|_| on_battlefield).map(|how| match how {
                PlacedFaceDown::Cast => as_cast(&cards[card.0 as usize].printed),
                PlacedFaceDown::Manifested => as_manifested(Chars::face_down()),
                PlacedFaceDown::Cloaked => as_manifested(Chars::disguised()),
            });
            let since = if p.sick { recent } else { settled };

            g.objects.insert(Object {
                controller: (on_battlefield || commands).then_some(p.player),
                tapped: on_battlefield && p.tapped,
                attached,
                damage: if on_battlefield { p.damage } else { 0 },
                counters,
                known_by: match p.zone {
                    Zone::Battlefield if face_down.is_some() => PlayerSet::one(p.player),
                    Zone::Library | Zone::Attractions | Zone::Schemes | Zone::Planes => {
                        PlayerSet::NONE
                    }
                    Zone::Hand => g.hand_seen_by(p.player),
                    Zone::Outside => PlayerSet::one(p.player),
                    _ => PlayerSet::ALL,
                },
                face_down,
                side: u8::from(p.transformed),
                ..Object::new(id, ObjKind::Card(card), p.zone, p.player, since)
            });
            g.zone_mut(p.zone, p.player).push(id);
            Ok(id)
        };
        for (i, deck) in self.decks.into_iter().enumerate() {
            let p = PlayerId(i as u8);
            let mut library = deck.main;
            let mut dealt = vec![];
            if self.random_hand[i] > library.len() {
                return Err(format!(
                    "player {i} can't have that many cards of their library in hand"
                ));
            }
            let mut rng = Rng::new(g.config.seed, STREAM_HAND + i as u64);
            for _ in 0..self.random_hand[i] {
                dealt.push(library.remove(rng.below(library.len())));
            }
            for card in library.into_iter().rev() {
                add(&mut g, Placement::new(p, Zone::Library, card), &[])?;
            }
            for card in dealt {
                add(&mut g, Placement::new(p, Zone::Hand, card), &[])?;
            }
            for Leader { card, color } in deck.commanders {
                let leads = Some(Leads(color));
                let there = self.position.is_some();
                let zone = if there { Zone::Command } else { Zone::Library };
                add(&mut g, Placement { leads, ..Placement::new(p, zone, card) }, &[])?;
            }
            for card in deck.sideboard {
                add(&mut g, Placement::new(p, Zone::Outside, card), &[])?;
            }
            for card in deck.attractions.into_iter().rev() {
                add(&mut g, Placement::new(p, Zone::Attractions, card), &[])?;
            }
            for card in deck.schemes.into_iter().rev() {
                add(&mut g, Placement::new(p, Zone::Schemes, card), &[])?;
            }
            for card in deck.planes.into_iter().rev() {
                add(&mut g, Placement::new(p, Zone::Planes, card), &[])?;
            }
            // [CR 613.7i, 902.3]
            if let Some(card) = deck.vanguard {
                add(&mut g, Placement::new(p, Zone::Command, card), &[])?;
            }
            g.choose_sheets(p, deck.stickers);
            g.players[i].notes = deck.notes;
        }
        for p in self.placed {
            let id = add(&mut g, p, &placed)?;
            placed.push(id);
        }
        g.cards = Arc::new(cards);
        g.objects.unsettle();
        g.apply_layers();
        for (i, team) in pools.iter().enumerate() {
            if team.iter().all(|p| self.life[p.index()].is_none()) {
                g.players[i].life = g.starting_life(PlayerId(i as u8));
            }
        }
        if let Some((active, step, number)) = self.position {
            g.turn.active = active;
            g.turn.regular = active;
            g.turn.number = number;
            g.turn.step = step;
            g.turn.starting = g.first_before(active, number);
            g.turn.queue = step.plan();
            g.skip_first_draw();
            g.count_turn(active);
            for i in 0..n {
                g.hand_over_planes(Some(PlayerId(i as u8)), g.planar_controller());
            }
            g.frames = vec![Frame::Turn];
            if !self.keep_library_order {
                g.propose(g.shuffle_all());
            }
        }
        Ok(g)
    }
}

impl Game {
    /// For tests: the next coins and dice come up like this. Each is a natural result and how
    /// many sides there are; a coin is a die with two sides, and 1 is a win, or heads.
    #[doc(hidden)]
    pub fn rig(&mut self, results: &[(u32, u32)]) {
        let all: Vec<_> = results.iter().map(|(n, of)| (*n as usize - 1, *of as usize)).collect();
        self.rng = Rng::giving(&all);
    }

    /// A game that is about to begin, without any cards.
    pub(crate) fn empty(config: Arc<Config>, n: usize) -> Game {
        let seed = config.seed;
        let mut g = Game {
            players: (0..n)
                .map(|_| Player {
                    reach: PlayerSet::ALL,
                    life: config.life(n),
                    counters: Counters::new(),
                    library: vec![],
                    hand: vec![],
                    graveyard: vec![],
                    outside: vec![],
                    tops: vec![],
                    attractions: vec![],
                    schemes: vec![],
                    planes: vec![],
                    planar_rolls: 0,
                    stickers: vec![],
                    notes: vec![],
                    mana: vec![],
                    lands_played: 0,
                    mulligans: 0,
                    turn_began: 0,
                    upkeep_began: 0,
                    last_upkeep_began: 0,
                    drew_from_empty: false,
                    casts: Default::default(),
                    dealt_by: Default::default(),
                    drawn: 0,
                    hurt: 0,
                    life_lost: 0,
                    drawn_in_step: 0,
                    discarded: false,
                    flipped: false,
                    expended: 0,
                    descended: 0,
                    dilemmas: 0,
                    companion: None,
                    speed: None,
                    tempted: 0,
                    marker: None,
                    completed: vec![],
                    designations: Designations::EMPTY,
                    resolved: Default::default(),
                    lost: None,
                    left: None,
                })
                .collect(),
            rng: Rng::new(seed, STREAM_GAME),
            shufflers: (0..n).map(|i| Rng::new(seed, STREAM_SHUFFLE + i as u64)).collect(),
            config,
            cards: Arc::default(),
            objects: Objects::default(),
            battlefield: vec![],
            stack: vec![],
            exile: vec![],
            ante: vec![],
            command: vec![],
            turn: Turn::before(PlayerId(0)),
            markers: vec![],
            at_marker: 0,
            owed: vec![],
            lasting: Shared::default(),
            unseen: vec![],
            first_drawn: vec![],
            next_obj: 0,
            clock: 0,
            frames: vec![Frame::Setup(Setup::Start)],
            pending: None,
            answer: None,
            chosen: None,
            committed: vec![],
            paid: None,
            triggered: vec![],
            delayed: vec![],
            returns: vec![],
            phased_out: vec![],
            time: None,
            titles: Default::default(),
            in_control: None,
            to_control: vec![],
            resolving: None,
            dungeons: Arc::default(),
            synonyms: Arc::default(),
            creature_names: Arc::default(),
            main: None,
            reference: None,
            quiet: Default::default(),
            stir: Default::default(),
            stand_in: None,
            result: None,
            decisions: 0,
            log: Shared::default(),
            history: Arc::default(),
        };
        g.objects.insert(Object::rules());
        g.settle_ranges();
        g
    }
    /// A game from decklists, starting with shuffling and opening hands.
    pub fn new<D: Into<Deck>>(config: Config, decks: Vec<D>) -> Result<Game, String> {
        Self::with_reference(config, decks, Reference::default())
    }
    /// The same, with all cards there are: see `GameBuilder::reference`.
    pub fn with_reference<D: Into<Deck>>(
        config: Config,
        decks: Vec<D>,
        all: Reference,
    ) -> Result<Game, String> {
        let mut b = GameBuilder::new(config, decks.len()).reference(all);
        b.decks = decks.into_iter().map(D::into).collect();
        b.build()
    }

    /// Continue until someone has to choose or the game is over (`None`).
    /// Calling it again without answering returns the same decision.
    pub fn run(&mut self) -> Option<&Decision> {
        loop {
            // Several at once if the simulation was cut short. [CR 730.1a]
            while self.result.is_some() && self.main.is_some() {
                self.end_subgame();
            }
            if self.result.is_some() || self.pending.is_some() {
                break;
            }
            let committing = matches!(self.frames.last(), Some(Frame::Events(_)));
            self.step();
            if committing
                && self.config.check_invariants
                && let Err(e) = self.check_invariants()
            {
                panic!("invariant violated after {:?}: {e}", self.committed);
            }
        }
        if self.result.is_some() { None } else { self.pending.as_ref() }
    }

    /// The decision the game is waiting on, if any.
    pub fn decision(&self) -> Option<&Decision> {
        self.pending.as_ref().filter(|_| self.result.is_none())
    }

    /// The spell or ability on the stack that is resolving, if the pending decision
    /// is part of that.
    pub fn resolving(&self) -> Option<ObjId> {
        self.frames.iter().find_map(|f| if let Frame::Run(r) = f { r.resolving() } else { None })
    }

    /// Answer the pending decision. If the answer is illegal, nothing changes.
    pub fn submit(&mut self, answer: Answer) -> Result<(), String> {
        let d = self.decision().ok_or("the game is not waiting for a decision")?;
        d.check(&answer)?;
        let d = self.pending.take().unwrap();
        self.accept(&d, answer, false);
        Ok(())
    }

    /// A player may concede at any time, even when it isn't their decision.
    // In a subgame, that is about the subgame.
    // [CR 104.3a, 101.1, 724.6, 405.6g]
    pub fn concede(&mut self, player: PlayerId) {
        if self.result.is_none() && self.player(player).lost.is_none() {
            self.commit(vec![Event::LoseGame { player, reason: LossReason::Conceded }]);
            // Whatever was being asked comes up again if it still matters. [CR 800.4a]
            (self.pending, self.chosen) = (None, None);
        }
    }

    /// A possible true state of the game, as far as `viewer` can tell: cards whose
    /// identity they don't know, face-down ones included, are exchanged at random,
    /// separately for each owner, and future randomness is reseeded. Work in progress stays, but a
    /// question for someone else is withdrawn, since its options depend on what
    /// they hold; `run` asks it afresh.
    ///
    /// Games that `viewer` can't tell apart have the same samples.
    pub fn sample(&self, viewer: PlayerId, seed: u64) -> Game {
        let mut g = self.clone();
        // The cards are relabelled, not the objects, so everything that refers to
        // one of them, such as the state a failed casting goes back to, agrees.
        let mut table = (*self.cards).clone();
        // What is in which hidden zone of which game is as unknown as anything else.
        let games: Vec<&Game> = self.with_main_games().collect();
        let mut rng = Rng::new(seed, STREAM_GAME);
        for i in 0..self.players.len() {
            let (mut inside, mut outside) = (vec![], vec![]);
            let (mut attractions, mut schemes, mut planes) = (vec![], vec![], vec![]);
            let mut agendas = vec![];
            for game in &games {
                game.unknown_cards(viewer, i, &mut inside, &mut outside);
                let p = &game.players[i];
                let decks = [
                    (&p.attractions, &mut attractions),
                    (&p.schemes, &mut schemes),
                    (&p.planes, &mut planes),
                ];
                for (deck, all) in decks {
                    let unknown = deck.iter().map(|o| game.obj(*o));
                    let unknown = unknown.filter(|o| !o.known_by.contains(viewer));
                    all.extend(unknown.filter_map(|o| match o.kind {
                        ObjKind::Card(c) => Some((c, None)),
                        _ => None,
                    }));
                }
                agendas.extend(game.unknown_agendas(viewer, i).into_iter().map(|c| (c, None)));
            }
            // Which cards come from the sideboard is no secret unless one has been brought
            // in without showing it.
            let mixed = inside.iter().any(|(c, _)| self.card(*c).from_outside);
            let mut pools =
                if mixed { vec![[inside, outside].concat()] } else { vec![inside, outside] };
            // These have card backs of their own, and only a conspiracy with hidden agenda is face
            // down in the command zone.
            pools.extend([attractions, schemes, planes, agendas]);
            for mut cards in pools {
                let mut rest: Vec<CardId> = cards.iter().map(|c| c.0).collect();
                // Whatever order they are really in makes no difference.
                rest.sort_by_key(|c| (self.card(*c).digest, *c));
                rng.shuffle(&mut rest);
                // What was cast face down has a morph or disguise ability, and it shows which.
                // [CR 702.37c, 702.37d, 702.168c, 708.6]
                cards.sort_by_key(|(_, with)| with.is_none());
                for (to, with) in cards {
                    let fits = |c: &CardId| {
                        let c = &self.card(*c).printed;
                        with.is_none() || has_morph(c) && as_cast(c).cast_with() == with
                    };
                    let from = rest.iter().position(fits).unwrap_or(0);
                    table[to.index()] = self.card(rest.remove(from)).clone();
                }
            }
            g.shufflers[i] = Rng::new(rng.next_u64(), STREAM_SHUFFLE + i as u64);
        }
        g.rng = Rng::new(rng.next_u64(), STREAM_GAME);
        g.pending.take_if(|d| d.decider != viewer);
        g.forget(&mut rng);
        g.relabel(&Arc::new(table));
        g.guess_names(viewer, &mut rng);
        g
    }
    /// The cards of the player with this number that `viewer` can't identify, with what each was
    /// cast face down with: those in the game, and those outside it.
    fn unknown_cards(
        &self,
        viewer: PlayerId,
        i: usize,
        inside: &mut Vec<(CardId, Option<Keyword>)>,
        outside: &mut Vec<(CardId, Option<Keyword>)>,
    ) {
        let p = &self.players[i];
        let unknown = |id: &&ObjId| !self.obj(**id).known_by.contains(viewer);
        let owned = |id: &&ObjId| {
            let o = self.obj(**id);
            o.owner.index() == i && o.face_down.is_some()
        };
        let public =
            self.battlefield.iter().chain(&self.phased_out).chain(&self.stack).chain(&self.exile);
        let ids = public.filter(owned).chain(&p.library).chain(&p.hand).filter(unknown);
        let known_card = |id: &ObjId| match self.obj(*id) {
            Object { kind: ObjKind::Card(c), face_down, .. } => {
                Some((*c, face_down.as_ref().and_then(FaceDown::cast_with)))
            }
            _ => None,
        };
        // Face-down cards in merged permanents as well. [CR 708.5, 731.2e]
        let merged = self.battlefield.iter().chain(&self.phased_out).map(|o| self.obj(*o));
        let merged = merged.filter(|o| o.owner.index() == i && !self.sees_parts(o, viewer));
        let hidden = merged.flat_map(|o| self.parts(o)).filter_map(|p| match p.kind {
            ObjKind::Card(c) => Some((c, p.face_down?.cast_with())),
            _ => None,
        });
        inside.extend(ids.filter_map(known_card).chain(hidden));
        // Those that are in the main game are among the cards there.
        let own = |id: &&ObjId| self.obj(**id).in_main.is_none();
        let usual = |id: &&ObjId| !self.stays_in_command_zone(&self.obj(**id).kind);
        let there = p.outside.iter().filter(own).filter(unknown).filter(usual);
        outside.extend(there.filter_map(known_card));
    }
    /// Leave out what says what has really happened, or how the real game was shuffled, here and in
    /// the main games.
    fn forget(&mut self, rng: &mut Rng) {
        (self.log, self.history) = (Shared::default(), Arc::default());
        Arc::make_mut(&mut self.config).seed = rng.next_u64();
        if let Some(outer) = &mut self.main {
            outer.game.rng = Rng::new(rng.next_u64(), STREAM_GAME);
            outer.game.forget(rng);
        }
    }
    /// Exchange the cards, here and in the main games.
    fn relabel(&mut self, table: &Arc<Vec<Card>>) {
        self.cards = table.clone();
        self.objects.unsettle(); // Other cards may be what they are now.
        for o in [&self.battlefield[..], &self.phased_out].concat() {
            self.remerge(o);
        }
        self.apply_layers();
        if let Some(outer) = &mut self.main {
            outer.game.relabel(table);
        }
    }
}
