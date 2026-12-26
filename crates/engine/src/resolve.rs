//! Resolving spells and abilities: an interpreter for the effect language
//! (CR 608), whose state is data like everything else.

use crate::{
    actions::{Act, Block, Group},
    announce::{Permit, targets_of_each, uses_x, ways},
    card::{
        Ability, After, Ballot, Body, Change, Chosen, Cost, Effect, Effects, Extra, InCombat,
        Keyword, Modify, Number, Ref, Slot, Under, Until, Value, Words,
    },
    chance::{Chance, Next},
    decision::{Choice, Kind, Reason},
    dungeons::Ahead,
    ending::Ending,
    eval::Scope,
    event::{DestroyedBy, Event, Joins, Move, MoveCause, simple_move},
    faces::Offer,
    frame::Frame,
    kinds::Has,
    replace::{PLACED_AT_BOTTOM, PLACED_ON_TOP, REGENERATE},
    state::*,
    stickers::{self, Sticking},
    teams::TeamOrder,
    token::{Token, TokenDef},
    types::{
        CardType, CounterKind, Counters, Entity, ManaSymbol, ManaType, ObjId, POISON, PlayerId,
        Sector, Title,
    },
    view::{AbilityId, Chars},
    words::{Word, WordKind},
};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, cmp::Ordering, sync::Arc};

/// Instructions being carried out.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Run {
    /// The spell or ability on the stack; `None` for mana abilities.
    obj: Option<ObjId>,
    /// It is a mana ability with {T} in its cost. [CR 106.12]
    tapped: bool,
    /// The mana it has made so far, and for whom.
    made: Vec<(PlayerId, ManaType)>,
    /// Which activation of a mana ability it is.
    serial: Option<u64>,
    scope: Scope,
    /// Parts not begun yet, last first.
    parts: Vec<Part>,
    /// Nested lists of instructions, each with the position of the next.
    blocks: Vec<Block>,
    /// Progress within the current instruction.
    doing: Doing,
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
enum Doing {
    /// About to begin an instruction.
    Nothing,
    /// They will cast this card, and choose as what. [CR 709.3, 712.8b]
    CastingAs(ObjId),
    /// They have to cast something if they can, and trying it has proved illegal.
    Tried,
    /// Players choose in turn; the choices so far. [CR 101.4, 608.2e]
    Choosing {
        left: Vec<PlayerId>,
        chosen: Vec<ObjId>,
        order: TeamOrder,
    },
    /// Colors chosen so far.
    Mana(Vec<ManaType>),
    /// Mana has been added.
    CountMana,
    /// Who still draws a card.
    /// How many cards each of these still draws, and whether it is settled that it is so many.
    Drawing(Vec<(PlayerId, u32, bool)>),
    /// The same, while a team chooses who goes first. [CR 121.2d]
    DrawOrder(Vec<(PlayerId, u32, bool)>),
    /// The word to be replaced in a text.
    OldWord(Word),
    /// How many symbols of a mana cost are done, and their mana.
    ManaOfCost(usize, Vec<ManaType>),
    /// Between which players life totals are redistributed, and whose the first of them get.
    Redistributing(Vec<PlayerId>, Vec<PlayerId>),
    /// The one of each team chosen so far, of those that share a life total. [CR 810.9d]
    OnePerTeam(Vec<PlayerId>),
    Searching(Search),
    /// What has been exiled so far, and whether the last of them is still on its way.
    Digging(Vec<Entity>),
    /// Who still votes, and the votes so far, as positions on the ballot. [CR 701.38]
    Voting(Vec<PlayerId>, Vec<(PlayerId, usize)>),
    /// Coins are flipped or dice rolled.
    Chance(Chance),
    /// One of these two piles is being chosen. [CR 700.3]
    Piles([Vec<Entity>; 2]),
    /// A sticker is being chosen.
    Sticking(Sticking),
    /// A player is about to face a villainous choice. [CR 701.55c]
    Facing(Box<Effect>),
    /// Store the new objects of the batch just committed.
    Store(Option<Slot>),
    /// The same if these events happen one after another: those still to come, and the new
    /// objects so far. [CR 701.40e, 701.58e]
    OneByOne(Vec<Event>, Vec<Entity>, Option<Slot>),
    /// The same for cards that were discarded. [CR 701.9c]
    Discarded(Slot),
    /// The same for cards that were milled. [CR 701.17c]
    Milled(Slot),
    /// This keyword action is about to be done. The result goes into the slot.
    Acting(Act, Option<Slot>),
    /// A special action is being paid for, which does this. [CR 116.1]
    /// If that fails, the game goes back to before it.
    Special(SpecialDoes, Option<Arc<Game>>),
    /// The same before X has been chosen, if the cost has any, and before paying.
    /// [CR 107.3a]
    BeginSpecial {
        player: PlayerId,
        cost: Vec<Cost>,
        does: SpecialDoes,
        before: Option<Arc<Game>>,
    },
    /// A payment was made or not. If it failed halfway, the game goes back to before it
    /// was begun, as if they had said no. [CR 118.3]
    Paying {
        then: Effects,
        or_else: Effects,
        before: Option<Arc<Game>>,
    },
    /// Add the excess damage that was just dealt to this number. [CR 120.10]
    CountExcess(Slot),
    /// Remember what was just dealt damage.
    Total(Slot),
    Dealt(Slot),
    /// Something was just exiled until this leaves the battlefield. [CR 610.3]
    PhasedUntil(ObjId, bool),
    ExiledUntil(ObjId),
    /// They will pay and are about to choose X. [CR 107.3f]
    ChoosingX,
    /// New targets are being chosen, for copies about to be made (with what they
    /// are copies of) or for objects on the stack. [CR 115.7, 707.10c]
    Retarget {
        left: Vec<(Option<ObjKind>, Retarget)>,
        done: Vec<Event>,
    },
}

/// What a special action does once its cost is paid.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub enum SpecialDoes {
    Events(Vec<Event>),
    Effects(Effects),
}
impl From<Vec<Event>> for SpecialDoes {
    fn from(all: Vec<Event>) -> Self {
        SpecialDoes::Events(all)
    }
}

/// Progress of a search. [CR 701.23]
#[derive(Clone, Hash, Debug, Default, Serialize, Deserialize)]
struct Search {
    stage: SearchStage,
    /// Which of a team does it next.
    order: TeamOrder,
    /// Players who are still to do what this stage is about.
    left: Vec<PlayerId>,
    /// Players who search.
    who: Vec<PlayerId>,
    found: Vec<ObjId>,
    /// Those who search their own library, perhaps among other zones.
    own: Vec<PlayerId>,
    /// What the one who is looking has chosen to cast meanwhile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    casting: Option<ObjId>,
}

#[derive(Clone, Copy, Hash, Debug, Default, Serialize, Deserialize)]
enum SearchStage {
    /// Finding out who chooses to.
    #[default]
    Who,
    /// The next player is looking and hasn't found anything yet.
    Look,
    /// They choose what to find.
    Find,
    /// All have, and effects do something about it.
    Found,
}

impl Run {
    /// Remember this for the instructions that are left.
    pub(crate) fn store(&mut self, slot: Slot, what: Vec<Entity>) {
        self.scope.slots.insert(slot, what);
    }
    /// What happens without using the stack, such as a mana ability.
    pub fn unstacked(scope: Scope, body: Arc<Body>) -> Self {
        let parts = vec![Part { body, targets: vec![], divided: vec![], lost: vec![] }];
        let doing = Doing::Nothing;
        let made = vec![];
        Run { obj: None, tapped: false, made, serial: None, scope, parts, blocks: vec![], doing }
    }
    /// What happens directly after an event because of the effect with this scope.
    pub fn afterwards(scope: Scope, effects: Effects) -> Self {
        let body = Arc::new(Body { effects, ..Body::default() });
        let (targets, divided) = (scope.targets.clone(), scope.divided.clone());
        let lost = scope.lost.clone();
        let parts = vec![Part { body, targets, divided, lost }];
        Run { parts, ..Run::unstacked(scope, Arc::default()) }
    }
    /// [CR 106.12]
    pub fn activated(self, serial: u64, tapped: bool) -> Self {
        Run { serial: Some(serial), tapped, ..self }
    }
    /// The activation, its source, and whose it is.
    pub fn serial(&self) -> Option<(u64, ObjId, PlayerId)> {
        self.serial.map(|s| (s, self.scope.source, self.scope.you))
    }
    /// Whether it is a special action that is being taken. [CR 116.2]
    pub fn is_special_action(&self) -> bool {
        matches!(self.doing, Doing::BeginSpecial { .. } | Doing::Special(..))
    }
    /// What is resolving, unless it is a mana ability.
    pub fn resolving(&self) -> Option<ObjId> {
        self.obj
    }
    pub(crate) fn you(&self) -> PlayerId {
        self.scope.you
    }
    /// Somebody else controls the ability from now on. [CR 901.10b]
    pub(crate) fn now_by(&mut self, p: PlayerId) {
        self.scope.you = p;
    }
}

impl Game {
    /// Take a special action that has a cost. If that can't be paid after all, the game
    /// goes back to `before`. X and how to pay for symbols are chosen just before paying.
    /// [CR 107.3d, 116.1, 118.13c]
    pub(crate) fn special(
        &mut self,
        player: PlayerId,
        cost: Vec<Cost>,
        scope: Scope,
        does: SpecialDoes,
        before: Arc<Game>,
    ) {
        let doing = Doing::BeginSpecial { player, cost, does, before: Some(before) };
        let run = Run { doing, parts: vec![], ..Run::unstacked(scope, Arc::default()) };
        self.frames.push(Frame::Run(Box::new(run)));
    }

    /// Start resolving the top object of the stack. [CR 608.1]
    pub(crate) fn begin_resolving(&mut self, obj: ObjId) {
        self.resolving = Some(obj);
        let o = self.obj(obj);
        let announced = o.announced.clone().expect("it is on the stack");
        let mut scope = self.stack_scope(obj, &announced);
        // [CR 608.2, 608.2a, 603.4]
        if let ObjKind::Ability(a) = &o.kind
            && a.only_if.as_ref().is_some_and(|c| !self.holds(c, &scope))
        {
            return self.propose(vec![Event::Cease { obj }]);
        }
        // [CR 608.2b]
        let mut parts = self.with_current_text(obj, &announced).parts;
        let (mut targeted, mut legal) = (false, false);
        let given = scope.given;
        for (p, part) in parts.iter_mut().enumerate() {
            scope.targets = part.targets.clone();
            scope.given = given.max(part.body.given);
            part.lost.clear();
            for (i, spec) in part.body.targets.iter().enumerate() {
                let each = announced.slots.get(&targets_of_each(p, i));
                let legal_still = |t: &Entity| {
                    self.is_legal_target(*t, &spec.what, &scope) && self.is_still_theirs(*t, each)
                };
                let keep: Vec<bool> = part.targets[i].iter().map(legal_still).collect();
                targeted |= !keep.is_empty();
                legal |= keep.contains(&true);
                if keep.contains(&false) {
                    part.lost.push(i);
                }
                let mut k = keep.iter();
                part.targets[i].retain(|_| *k.next().unwrap());
                if !part.divided[i].is_empty() {
                    let mut k = keep.iter();
                    part.divided[i].retain(|_| *k.next().unwrap());
                }
            }
        }
        // [CR 702.140a, 702.140b]
        let merges = parts.iter().any(|p| {
            !p.targets.concat().is_empty()
                && p.body.effects.iter().any(|e| matches!(e, Effect::Merge(_)))
        });
        let mutating = o.announced.as_ref().is_some_and(|a| {
            let targets = |p: &Part| !p.targets.concat().is_empty();
            let merge = |e: &Effect| matches!(e, Effect::Merge(_));
            a.parts.iter().any(|p| targets(p) && p.body.effects.iter().any(merge))
        });
        if targeted && !legal && mutating {
            // It is an ordinary creature spell from now on. [CR 608.3b, 702.140b]
        } else if targeted && !legal && o.is_bestowed() {
            // It goes on as a creature spell. [CR 608.3b, 702.103e]
            self.commit(vec![Event::EndBestowed { obj }]);
        } else if targeted && !legal {
            return self.leave_stack(obj, MoveCause::NoTargets);
        }
        let o = self.obj(obj);
        if let (false, Some(p)) = (matches!(o.kind, ObjKind::Ability(_)), o.controller) {
            let c = self.chars(obj);
            let name = c.same_as.as_ref().unwrap_or(&c.name).clone();
            let resolved = &mut self.players[p.index()].resolved;
            resolved.entry(name).and_modify(|again| *again = true).or_insert(false);
        }
        if let ObjKind::Ability(a) = &self.obj(obj).kind
            && let (source, Some(which)) = (a.source, a.index)
        {
            let all = &mut self.turn.resolutions;
            match all.iter_mut().find(|(o, a, _)| (*o, *a) == (source, which)) {
                Some((_, _, n)) => *n += 1,
                None => all.push((source, which, 1)),
            }
        }
        // [CR 303.2, 306.2, 310.2, 608.3, 608.3a]
        if self.chars(obj).types.is_permanent() && !merges {
            let controller = self.obj(obj).controller;
            let m = Move::new(obj, Zone::Battlefield, MoveCause::Resolve);
            // An Aura spell's target. [CR 303.4, 608.3b, 608.3c]
            let attached = parts.first().and_then(|p| p.targets.first()?.first().copied());
            return self.propose(vec![Event::Move(Move { controller, attached, ..m })]);
        }
        scope.targets.clear();
        scope.given = given;
        parts.reverse();
        let doing = Doing::Nothing;
        self.frames.push(Frame::Run(Box::new(Run {
            obj: Some(obj),
            tapped: false,
            made: vec![],
            serial: None,
            scope,
            parts,
            blocks: vec![],
            doing,
        })));
    }

    /// With the instructions as they are now: a text-changing effect may have changed a
    /// spell since it was cast. [CR 612.1]
    pub(crate) fn with_current_text(&self, obj: ObjId, announced: &Announced) -> Announced {
        let mut out = announced.clone();
        if !matches!(self.obj(obj).kind, ObjKind::Ability(_)) {
            let now = self.bodies(obj, &announced.modes, &[]);
            for (part, body) in out.parts.iter_mut().zip(now) {
                part.body = body;
            }
        }
        out
    }

    /// The last step of resolving, or all there is if it doesn't. What has triggered meanwhile
    /// waits until after this. [CR 608.2n, 608.2p, 608.2b]
    fn leave_stack(&mut self, obj: ObjId, cause: MoveCause) {
        if self.present(obj).is_none() {
            return; // It has already left. [CR 608.2m]
        }
        if let Some(effects) = self.instead_of_graveyard(obj).filter(|_| cause == MoveCause::Done) {
            let o = self.obj(obj);
            let scope = Scope::new(obj, o.controller.unwrap_or(o.owner));
            return self.frames.push(Frame::Run(Box::new(Run::afterwards(scope, effects))));
        }
        self.propose(vec![match self.obj(obj).kind {
            ObjKind::Ability(_) => Event::Cease { obj },
            _ => simple_move(obj, Zone::Graveyard, cause),
        }]);
    }

    pub(crate) fn step_run(&mut self, mut f: Box<Run>) {
        // Finish what the previous step began.
        match std::mem::replace(&mut f.doing, Doing::Nothing) {
            Doing::Store(slot) => {
                if let Some(slot) = slot {
                    f.scope.slots.insert(slot, self.just_made());
                }
            }
            Doing::OneByOne(mut left, mut made, slot) => {
                made.extend(self.just_made());
                if !left.is_empty() {
                    let next = left.remove(0);
                    f.doing = Doing::OneByOne(left, made, slot);
                    return self.go_on(f, vec![next]);
                }
                if let Some(slot) = slot {
                    f.scope.slots.insert(slot, made);
                }
            }
            Doing::Acting(act, slot) => f.blocks.extend(self.begin_acts(act, slot)),
            // The whole process again, one time after another. [CR 701.55c]
            Doing::Facing(once) => {
                let times = self.committed.iter().find_map(|e| match e {
                    Event::Do { act: Act::VillainousChoice, amount, .. } => Some(*amount),
                    _ => None,
                });
                let all = std::iter::repeat_n(*once, times.unwrap_or(0) as usize);
                f.blocks.push(Block::new(all.collect()));
            }
            // Several, if several were milled. [CR 701.17d]
            Doing::Milled(slot) => {
                let new = self.committed.iter().filter_map(|e| match e {
                    Event::Move(Move { became, cause: MoveCause::Mill, .. }) => {
                        became.filter(|o| !self.obj(*o).zone.is_hidden())
                    }
                    _ => None,
                });
                let new = new.map(Entity::Object).collect();
                f.scope.slots.insert(slot, new);
            }
            Doing::Discarded(slot) => {
                let new = self.committed.iter().filter_map(|e| match e {
                    Event::Move(Move { became, shown, .. }) => became.filter(|o| {
                        let hidden = [Zone::Library, Zone::Hand].contains(&self.obj(*o).zone);
                        *shown || !hidden
                    }),
                    _ => None,
                });
                let new = new.map(Entity::Object).collect();
                f.scope.slots.insert(slot, new);
            }
            Doing::Paying { then, or_else, before } => {
                let block = match (self.paid.take(), before) {
                    (Some(receipt), _) => {
                        f.scope.slots.extend(receipt.slots);
                        then
                    }
                    (None, Some(before)) => return self.go_back_to(before),
                    (None, None) => or_else,
                };
                f.blocks.push(Block::new(block));
            }
            Doing::Special(does, before) => {
                return match (self.paid.take(), before) {
                    (Some(_), _) => match does {
                        SpecialDoes::Events(does) => self.propose(does),
                        SpecialDoes::Effects(all) => {
                            self.frames.push(Frame::Run(Box::new(Run::afterwards(f.scope, all))));
                        }
                    },
                    (None, Some(before)) => self.go_back_to(before),
                    (None, None) => {}
                };
            }
            Doing::BeginSpecial { player, cost, mut does, before } => {
                if cost.iter().any(uses_x) {
                    let Some(x) = self.take_number() else {
                        let max = self.x_limit(player, &cost, &f.scope);
                        f.doing = Doing::BeginSpecial { player, cost, does, before };
                        self.frames.push(Frame::Run(f));
                        return self.ask(player, Reason::X, Kind::Number { min: 0, max });
                    };
                    f.scope.x = x as i32;
                    if let SpecialDoes::Events(does) = &mut does {
                        for e in does {
                            if let Event::TurnFaceUp { x, .. } = e {
                                *x = Some(f.scope.x);
                            }
                        }
                    }
                }
                let scope = f.scope.clone();
                f.doing = Doing::Special(does, before);
                self.frames.push(Frame::Run(f));
                return self.pay(player, &cost, scope);
            }
            // [CR 106.12a, 106.12b]
            Doing::CountMana => {
                f.made.extend(self.committed.iter().flat_map(|e| match e {
                    Event::AddMana { player, mana, .. } => {
                        mana.iter().map(|m| (*player, m.kind)).collect::<Vec<_>>()
                    }
                    _ => vec![],
                }));
            }
            Doing::CountExcess(slot) => {
                let all = self.committed.iter().map(|e| match e {
                    Event::Excess { amount, .. } => *amount as i32,
                    _ => 0,
                });
                f.scope.numbers.insert(slot, all.sum());
            }
            Doing::Total(slot) => {
                let all = self.committed.iter().map(|e| match e {
                    Event::LoseLife { amount, .. } => *amount as i32,
                    Event::PutCounters { count, .. } => *count as i32,
                    _ => 0,
                });
                f.scope.numbers.insert(slot, all.sum());
            }
            Doing::Dealt(slot) => {
                let all = self.committed.iter().filter_map(|e| match e {
                    Event::Damage { target, .. } => Some(*target),
                    _ => None,
                });
                f.scope.slots.insert(slot, all.collect::<Vec<_>>());
            }
            Doing::PhasedUntil(host, tapped) => {
                let phased = self.committed.iter().filter_map(|e| match e {
                    Event::PhaseOut { obj, with: None, .. } => {
                        Some((*obj, self.obj(*obj).phased.as_ref()?.timestamp))
                    }
                    _ => None,
                });
                let phased = phased.collect();
                let back = Return { host, objects: vec![], phased, tapped };
                return self.go_on(f, vec![Event::CreateReturn(back)]);
            }
            // If that has left as well, they return at once.
            Doing::ExiledUntil(host) => {
                let moves = self.committed.iter().filter_map(|e| match e {
                    Event::Move(m) => Some(m),
                    _ => None,
                });
                let moved = moves.flat_map(|m| m.all_new().map(|new| (new, self.obj(m.obj).zone)));
                let objects = moved.collect();
                return self.go_on(
                    f,
                    vec![Event::CreateReturn(Return {
                        host,
                        objects,
                        phased: vec![],
                        tapped: false,
                    })],
                );
            }
            other => f.doing = other,
        }
        let Some(block) = f.blocks.last_mut() else {
            // The next part, or the end.
            return match f.parts.pop() {
                Some(part) => {
                    f.scope.targets = part.targets;
                    f.scope.divided = part.divided;
                    f.scope.lost = part.lost;
                    // Of a spell, each ability can be from somewhere else. [CR 607.5]
                    if f.obj == Some(f.scope.source) {
                        f.scope.given = part.body.given;
                    }
                    f.blocks.push(Block::new(part.body.effects.clone()));
                    self.frames.push(Frame::Run(f));
                }
                // Its trigger event is over once the whole ability has resolved.
                // [CR 106.12a, 605.4a]
                None if !f.made.is_empty() => {
                    let (obj, made) = (f.scope.source, std::mem::take(&mut f.made));
                    let otherwise = !f.tapped;
                    let who = self.apnap().filter(|p| made.iter().any(|(q, _)| p == q));
                    let event = |player| {
                        let kinds = made.iter().filter(|(p, _)| *p == player).map(|(_, k)| *k);
                        Event::TappedForMana { player, obj, kinds: kinds.collect(), otherwise }
                    };
                    let events = who.map(event).collect();
                    self.go_on(f, events);
                }
                None => {
                    if let Some(obj) = f.obj {
                        self.leave_stack(obj, MoveCause::Done);
                    }
                }
            };
        };
        let effects = block.effects.clone();
        let Some(effect) = effects.get(block.next) else {
            return self.end_block(f);
        };
        block.next += 1;
        if let Some(Group { number, who, it, kind }) = block.group.take() {
            f.scope.numbers.insert("#n".into(), number as i32);
            f.scope.slots.insert("#who".into(), who);
            f.scope.slots.insert("#it".into(), it);
            f.scope.slots.remove("#out");
            if let Some(t) = kind {
                f.scope.words.insert("#kind".into(), Chosen::Word(Word::Subtype(t)));
            }
        }
        // [CR 608.2b]
        if effect.numbers().into_iter().any(|v| f.scope.unknown(v)) {
            return self.frames.push(Frame::Run(f));
        }
        self.carry_out(f, effect);
    }

    /// Go on after a list of instructions, or do all of it again for the next one.
    fn end_block(&mut self, mut f: Box<Run>) {
        let block = f.blocks.last_mut().expect("it has ended");
        let Some(each) = block.each.as_mut().filter(|e| !e.left.is_empty()) else {
            f.blocks.pop();
            return self.frames.push(Frame::Run(f));
        };
        // [CR 805.6]
        let players =
            each.left.iter().map(|e| if let Entity::Player(p) = e { Some(*p) } else { None });
        if let Some(mut left) = players.collect::<Option<Vec<_>>>()
            && block.effects.iter().any(Effect::asks)
        {
            let settled = self.settle_first(&mut left, &mut each.order, |_, _| true);
            each.left = left.into_iter().map(Entity::Player).collect();
            if let Err((asked, options)) = settled {
                self.frames.push(Frame::Run(f));
                return self.ask_team(asked, options);
            }
        }
        let can = match each.left[0] {
            Entity::Player(p) if each.order == TeamOrder::Settled => vec![Entity::Player(p)],
            _ => self.next_of(&each.left),
        };
        each.order = TeamOrder::Open;
        let next = match (self.take_entities(), &can[..]) {
            (Some(v), _) => v[0],
            (None, [one]) => *one,
            _ => {
                // Whoever controls the spell or ability chooses the order. [CR 608.2f]
                let p = f.scope.you;
                self.frames.push(Frame::Run(f));
                let kind = Kind::Select { from: can, min: 1, max: 1, ordered: false };
                return self.ask(p, Reason::ChooseObjects, kind);
            }
        };
        each.left.retain(|e| *e != next);
        f.scope.slots.insert(each.slot.clone(), vec![next]);
        block.next = 0;
        self.frames.push(Frame::Run(f));
    }

    /// Carry out one instruction. It has already been counted as done, so going on
    /// asking about it means setting the position back. [CR 608.2c]
    fn carry_out(&mut self, mut f: Box<Run>, effect: &Effect) {
        let again = |mut f: Box<Run>, doing| {
            f.blocks.last_mut().expect("it came from there").next -= 1;
            f.doing = doing;
            Frame::Run(f)
        };
        let s = &f.scope;
        let you = s.you;
        match effect {
            // [CR 106.4]
            Effect::AddMana(kinds) => {
                let source = s.source;
                let mana = kinds.iter().map(|k| self.mana_from(*k, source)).collect();
                self.add_mana(f, vec![Event::AddMana { player: you, mana, tapped: None }]);
            }
            Effect::AddManaTo { who, mana } => {
                let source = s.source;
                let events = self.ref_players(who, s).into_iter().map(|player| Event::AddMana {
                    player,
                    mana: mana.iter().map(|k| self.mana_from(*k, source)).collect(),
                    tapped: None,
                });
                let events = events.collect();
                self.add_mana(f, events);
            }
            // Symbol by symbol. {X} is 0. [CR 106.8, 106.9, 106.10, 106.11, 107.3g]
            Effect::AddManaCost { of } => {
                let costs = self.refs(of, s).into_iter().filter_map(Entity::object);
                let costs = costs.filter_map(|o| self.chars(o).mana_cost.clone());
                let symbols: Vec<_> = costs.flat_map(|m| m.0).collect();
                let (mut done, mut picked) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::ManaOfCost(n, v) => (n, v),
                    _ => (0, vec![]),
                };
                while let Some(symbol) = symbols.get(done) {
                    let mut options = ways(*symbol);
                    options.retain(|c| *c != Choice::PayLife);
                    let way = match options[..] {
                        [] => None,
                        [one] => Some(one),
                        _ => match self.take_choice() {
                            Some(i) => Some(options[i]),
                            None => {
                                self.frames.push(again(f, Doing::ManaOfCost(done, picked)));
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(you, Reason::ManaColor, kind);
                            }
                        },
                    };
                    let colorless = |n: u32| (ManaType::Colorless, n);
                    let (kind, n) = match (way, *symbol) {
                        (Some(Choice::PayMana(t)), _) => (t, 1),
                        (Some(Choice::PayGeneric(n)), _) | (_, ManaSymbol::Generic(n)) => {
                            colorless(n)
                        }
                        (_, ManaSymbol::Colored(c)) => (c.into(), 1),
                        (_, ManaSymbol::X) => colorless(0),
                        _ => colorless(1), // {C} and {S}
                    };
                    picked.extend(std::iter::repeat_n(kind, n as usize));
                    done += 1;
                }
                let source = f.scope.source;
                let mana: Vec<_> = picked.into_iter().map(|k| self.mana_from(k, source)).collect();
                self.add_mana(f, vec![Event::AddMana { player: you, mana, tapped: None }]);
            }
            // [CR 106.1a, 106.5, 106.6, 106.7]
            Effect::AddManaOf { who, choices, count, same, only, when_spent, keep } => {
                let Some(player) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let n = self.count(count, s);
                let choices = self.palette(choices, s);
                let mut picked = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Mana(v) => v,
                    _ => vec![],
                };
                picked.extend(self.take_choice().map(|i| choices[i]));
                if let [one] = choices[..] {
                    picked = vec![one; n];
                } else if *same && picked.len() == 1 {
                    picked = vec![picked[0]; n];
                }
                if picked.len() < n && !choices.is_empty() {
                    let options = choices.iter().map(|m| Choice::Mana(*m)).collect();
                    self.frames.push(again(f, Doing::Mana(picked)));
                    let kind = Kind::Choose { options, reverses: None };
                    return self.ask(player, Reason::ManaColor, kind);
                }
                let (source, keep) = (f.scope.source, *keep);
                let rider = (!only.is_empty() || when_spent.is_some()).then(|| {
                    let only = self.settled_spending(only, &f.scope);
                    let when_spent = when_spent.clone();
                    Arc::new(Rider { controller: player, only, when_spent })
                });
                let one = |k| Mana { rider: rider.clone(), keep, ..self.mana_from(k, source) };
                let mana: Vec<_> = picked.into_iter().map(one).collect();
                self.add_mana(f, vec![Event::AddMana { player, mana, tapped: None }]);
            }
            // One at a time, in the order they like.
            Effect::ActivateMana { who, what } => {
                let mut done = match &f.doing {
                    Doing::Choosing { chosen, .. } => chosen.clone(),
                    _ => vec![],
                };
                f.doing = Doing::Nothing;
                let s = &f.scope;
                let Some(p) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let mut options = self.mana_abilities(p);
                options.retain(|c| match c {
                    Choice::Activate { obj, .. } => {
                        !done.contains(obj) && self.matches((*obj).into(), what, s)
                    }
                    _ => false,
                });
                if options.is_empty() {
                    return self.frames.push(Frame::Run(f));
                }
                let answer = self.take_choice().map(|i| options[i]);
                if let Some(Choice::Activate { obj, .. }) = answer {
                    done.push(obj);
                }
                self.frames.push(again(
                    f,
                    Doing::Choosing { left: vec![], chosen: done, order: TeamOrder::Settled },
                ));
                match answer {
                    Some(Choice::Activate { obj, ability }) => {
                        let a = self.mana_ability(p, obj, ability);
                        self.frames.push(Frame::ManaAbility(a));
                    }
                    _ => {
                        let kind = Kind::Choose { options, reverses: None };
                        self.ask(p, Reason::ManaAbilities, kind);
                    }
                }
            }
            Effect::Get { who, what } => {
                let mut who = self.ref_players(who, s);
                who.retain(|p| !self.player(*p).designations.contains(*what));
                let events = who.into_iter().map(|player| Event::Get { player, what: *what });
                let events = events.collect();
                self.go_on(f, events);
            }
            Effect::CountTempting { who } => {
                let who = self.ref_players(who, s).into_iter();
                let events = who.map(|player| Event::Tempted { player }).collect();
                self.go_on(f, events);
            }
            // [CR 702.179c]
            Effect::BecomeLevel { what, to } => {
                let to = self.count(to, s) as u32;
                let events = self.ref_objects(what, s).into_iter();
                let events = events.map(|obj| Event::Level { obj, to }).collect();
                self.go_on(f, events);
            }
            // Nothing happens to who is the monarch already, but taking the initiative again is
            // something. [CR 727.5]
            Effect::Take { who, title } => {
                let mut who = self.ref_players(who, s);
                who.retain(|p| *title != Title::Monarch || self.titles.get(title) != Some(p));
                let events = who.into_iter().map(|player| Event::Take { player, title: *title });
                let events = events.collect();
                self.go_on(f, events);
            }
            Effect::Restart { leaving } => {
                // However far away. [CR 728.7, 801.17]
                let kept = self.ref_objects(leaving, &Scope { beyond: true, ..s.clone() });
                self.restart(you, &kept, f);
            }
            Effect::Subgame { winners } => {
                let winners = winners.clone();
                self.frames.push(Frame::Run(f));
                self.begin_subgame(winners);
            }
            Effect::EndTurn => self.end_turn(f, Ending::Turn),
            Effect::EndCombatPhase => self.end_turn(f, Ending::Combat),
            Effect::ControlNextTurn { who } => {
                let who = self.ref_players(who, s).into_iter();
                let events = who.map(|player| Event::ControlNextTurn { player, by: you }).collect();
                self.go_on(f, events);
            }
            Effect::Venture { into } => {
                let ahead = self.ahead(you, *into);
                let (reason, names) = match &ahead {
                    Ahead::Complete(dungeon) => {
                        self.frames.push(again(f, Doing::Nothing));
                        let done = Event::CompleteDungeon { player: you, dungeon: *dungeon };
                        return self.propose(vec![done]);
                    }
                    Ahead::Dungeons(all) => {
                        (Reason::Dungeon, all.iter().map(|c| c.name.clone()).collect::<Vec<_>>())
                    }
                    Ahead::Rooms(dungeon, all) => {
                        let c = self.chars(*dungeon);
                        let names = all.iter().filter_map(|r| c.room_name(*r).cloned());
                        (Reason::Room, names.collect())
                    }
                };
                let i = match names.len() {
                    // They own no such card.
                    0 => return self.frames.push(Frame::Run(f)),
                    1 => 0,
                    _ => match self.take_choice() {
                        Some(i) => i,
                        None => {
                            let source = s.source;
                            self.frames.push(again(f, Doing::Nothing));
                            return self.ask_about(you, reason, Kind::Name { names }, Some(source));
                        }
                    },
                };
                let event = match ahead {
                    Ahead::Rooms(dungeon, all) => {
                        Event::EnterRoom { player: you, dungeon, room: all[i] }
                    }
                    Ahead::Dungeons(mut all) => {
                        let card = all.swap_remove(i);
                        Event::EnterDungeon { player: you, card, became: None }
                    }
                    Ahead::Complete(_) => unreachable!("it was dealt with above"),
                };
                self.go_on(f, vec![event]);
            }
            Effect::BecomeTime(to) => {
                let events = self.becomes(*to).into_iter().collect();
                self.go_on(f, events);
            }
            // Those that are flipped stay so, and nothing happens. [CR 710.4]
            Effect::Flip(what) => {
                let all = self.ref_objects(what, s).into_iter();
                let all = all.filter(|o| self.obj(*o).zone == Zone::Battlefield);
                let events = all.map(|obj| Event::Flip { obj }).collect();
                self.go_on(f, events);
            }
            Effect::Prepare(what) => {
                let all = self.ref_objects(what, s).into_iter().filter(|o| self.can_prepare(*o));
                let events = all.map(|obj| Event::Prepare { obj, on: true }).collect();
                self.go_on(f, events);
            }
            Effect::Merge(what) => {
                let (spell, onto) = (f.obj, self.ref_objects(what, s).first().copied());
                let (Some(spell), Some(onto)) = (spell, onto) else {
                    return self.frames.push(Frame::Run(f));
                };
                let Some(over) = self.take_yes() else {
                    self.frames.push(again(f, Doing::Nothing));
                    return self.ask(you, Reason::MergeOver, Kind::YesNo);
                };
                self.go_on(f, vec![Event::Merge { spell, onto, over }]);
            }
            // They stay where they are if they can't be melded. [CR 701.42a, 701.42c, 713.6]
            Effect::Meld { what, tapped, combat } => {
                let pair = self.ref_objects(what, s);
                let events = match pair[..] {
                    [a, b] if self.melded(a, b).is_some() => vec![Event::Move(Move {
                        melds: Some(b),
                        tapped: *tapped,
                        joins: self.joins(combat.as_ref(), s),
                        controller: Some(you),
                        by: Some(you),
                        ..Move::new(a, Zone::Battlefield, MoveCause::Effect)
                    })],
                    _ => vec![],
                };
                self.go_on(f, events);
            }
            Effect::Unprepare(what) => {
                let all = self.ref_objects(what, s).into_iter();
                let all = all.filter(|o| self.obj(*o).prepared.is_some());
                let events = all.map(|obj| Event::Prepare { obj, on: false }).collect();
                self.go_on(f, events);
            }
            // [CR 709.5f, 709.5g]
            Effect::Door { what, unlock, lock } => {
                let mut all = vec![];
                for obj in self.ref_objects(what, s) {
                    for locked in [true, false] {
                        if if locked { *unlock } else { *lock } {
                            all.extend(
                                self.doors(obj, locked).into_iter().map(|h| (obj, h, locked)),
                            );
                        }
                    }
                }
                all.sort();
                let i = match all.len() {
                    0 => return self.frames.push(Frame::Run(f)),
                    1 => 0,
                    _ => match self.take_choice() {
                        Some(i) => i,
                        None => {
                            let options = all.iter();
                            let options = options
                                .map(|(obj, half, _)| Choice::Door { obj: *obj, half: *half });
                            let options = options.collect();
                            let source = s.source;
                            self.frames.push(again(f, Doing::Nothing));
                            let kind = Kind::Choose { options, reverses: None };
                            return self.ask_about(you, Reason::WhichDoor, kind, Some(source));
                        }
                    },
                };
                let (obj, half, unlock) = all[i];
                self.go_on(f, vec![Event::Door { obj, half, by: you, unlock }]);
            }
            Effect::IncreaseSpeed { who, by } => {
                let by = self.count(by, s) as u32;
                let to = |p: PlayerId| self.player(p).speed.unwrap_or(0) + by;
                let who = self.ref_players(who, s).into_iter().filter(|_| by > 0);
                let events = who.map(|p| Event::Speed { player: p, to: to(p) }).collect();
                self.go_on(f, events);
            }
            Effect::Given => unreachable!("it has been filled in"),
            // [CR 106.13]
            Effect::TakeMana { from, to } => {
                let mut events = vec![];
                let to = self.ref_players(to, s).first().copied();
                for player in self.ref_players(from, s) {
                    let mana = self.player(player).mana.clone();
                    if !mana.is_empty() {
                        events.push(Event::EmptyMana { player, after: None });
                        events.extend(to.map(|to| Event::AddMana {
                            player: to,
                            mana,
                            tapped: None,
                        }));
                    }
                }
                self.go_on(f, events);
            }
            // [CR 120.2b, 609.7]
            Effect::Damage { source, to, amount, excess_to, excess, dealt: whom } => {
                let mut events = vec![];
                let mut deal = |source, target, amount| {
                    events.push(Event::Damage { source, target, amount, combat: false });
                };
                let elsewhere = excess_to.as_ref().map(|r| self.refs(r, s));
                let mut dealt: Vec<(ObjId, u32)> = vec![];
                let from_others = *source != Ref::This;
                for source in self.refs(source, s).into_iter().filter_map(Entity::object) {
                    let mut own = Cow::Borrowed(s);
                    if from_others {
                        own.to_mut().slots.insert("source".into(), vec![source.into()]);
                    }
                    let deathtouch = self.chars(source).has(Keyword::Deathtouch);
                    for target in self.refs(to, s) {
                        let mut amount = self.value(amount, &own, Some(target)).max(0) as u32;
                        // [CR 120.4a]
                        if let (Some(others), Some(o)) = (&elsewhere, target.object())
                            && let Some(most) = self.can_take(o, deathtouch)
                        {
                            let so_far = dealt.iter().filter(|d| d.0 == o).map(|d| d.1).sum();
                            let kept = amount.min(most.saturating_sub(so_far));
                            others.iter().for_each(|e| deal(source, *e, amount - kept));
                            amount = kept;
                            dealt.push((o, kept));
                        }
                        deal(source, target, amount);
                    }
                }
                if let Some(slot) = whom {
                    f.doing = Doing::Dealt(slot.clone());
                }
                if let Some(slot) = excess {
                    f.scope.numbers.insert(slot.clone(), 0);
                    f.doing = Doing::CountExcess(slot.clone());
                }
                self.go_on(f, events);
            }
            // Gaining 0 life is not an event. [CR 119.3, 119.9]
            Effect::GainLife { who, amount } | Effect::LoseLife { who, amount, .. } => {
                let gain = matches!(effect, Effect::GainLife { .. });
                let mut events = vec![];
                for player in self.ref_players(who, s) {
                    let amount = self.value(amount, s, Some(Entity::Player(player))).max(0) as u32;
                    if amount > 0 {
                        events.push(if gain {
                            Event::GainLife { player, amount, lifelink: None }
                        } else {
                            let radiation =
                                matches!(effect, Effect::LoseLife { radiation: true, .. });
                            Event::LoseLife {
                                player,
                                amount,
                                damage: false,
                                paid: false,
                                radiation,
                            }
                        });
                    }
                }
                if let Effect::LoseLife { slot: Some(slot), .. } = effect {
                    f.doing = Doing::Total(slot.clone());
                }
                self.go_on(f, events);
            }
            // They gain or lose the difference, and with them their team. [CR 119.5, 701.10d, 810.9c]
            Effect::SetLife { who, to } => {
                let who = self.ref_players(who, s);
                let doing = std::mem::replace(&mut f.doing, Doing::Nothing);
                let who = match self.one_per_team(who, None, doing) {
                    Ok(who) => who,
                    Err((chosen, asked, options)) => {
                        self.frames.push(again(f, Doing::OnePerTeam(chosen)));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(asked, Reason::OneOfTeam, kind);
                    }
                };
                let set = |p| (p, self.value(to, s, Some(Entity::Player(p))));
                let totals = who.into_iter().map(set);
                let events = totals.filter_map(|(p, to)| self.life_becomes(p, to)).collect();
                self.go_on(f, events);
            }
            // All of it or nothing, and nothing between teammates who share a life total.
            // [CR 119.7, 119.8, 701.12a, 701.12c, 810.9e]
            Effect::ExchangeLife(who) => {
                let who = self.ref_players(who, s);
                let mut events = vec![];
                if let [a, b] = who[..] {
                    let [x, y] = [a, b].map(|p| self.player(p).life);
                    events.extend(self.life_becomes(a, y));
                    events.extend(self.life_becomes(b, x));
                }
                if events.iter().any(|e| self.cant_happen(e)) {
                    events.clear();
                }
                self.go_on(f, events);
            }
            // Each of them in turn order gets one of those that are left, as long as everybody can get
            // one in the end. [CR 119.7, 119.8]
            Effect::RedistributeLife(who) => {
                let (who, mut from) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Redistributing(who, from) => (who, from),
                    doing => {
                        // Only one of each team. [CR 810.9f]
                        let who = self.ref_players(who, s);
                        match self.one_per_team(who, Some(you), doing) {
                            Ok(who) => (who, vec![]),
                            Err((chosen, asked, options)) => {
                                self.frames.push(again(f, Doing::OnePerTeam(chosen)));
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(asked, Reason::OneOfTeam, kind);
                            }
                        }
                    }
                };
                if let Some(player) = who.get(from.len()).copied() {
                    let left: Vec<_> = who.iter().filter(|q| !from.contains(q)).copied().collect();
                    let works = |of: &PlayerId| {
                        let rest: Vec<_> = left.iter().filter(|q| *q != of).copied().collect();
                        self.can_get_life_of(player, *of)
                            && self.can_share_out(&who[from.len() + 1..], &rest)
                    };
                    let can: Vec<_> = left.iter().filter(|q| works(q)).copied().collect();
                    let of = match (&can[..], self.take_choice()) {
                        (_, Some(i)) => can[i],
                        ([one], None) => *one,
                        _ => {
                            let option = |of| Choice::LifeTotal { player, of };
                            let options = can.into_iter().map(option).collect();
                            self.frames.push(again(f, Doing::Redistributing(who, from)));
                            let kind = Kind::Choose { options, reverses: None };
                            return self.ask(you, Reason::LifeTotal, kind);
                        }
                    };
                    from.push(of);
                    return self.frames.push(again(f, Doing::Redistributing(who, from)));
                }
                let new = who.iter().zip(from).map(|(p, of)| (*p, self.player(of).life));
                let events = new.filter_map(|(p, to)| self.life_becomes(p, to)).collect();
                self.go_on(f, events);
            }
            // [CR 701.14a, 701.14b, 701.14c, 701.14d]
            Effect::Pair(a, b) => {
                let one = |r| self.ref_objects(r, s).first().copied();
                let pair = one(a).zip(one(b)).filter(|(a, b)| {
                    let free = |o| self.obj(o).paired.is_none();
                    let yours = self.obj(*a).controller == Some(you);
                    self.can_be_paired(*a, *b) && yours && free(*a) && free(*b)
                });
                self.go_on(f, pair.map(|(a, b)| Event::Pair { a, b }).into_iter().collect());
            }
            Effect::Fight(a, b) => {
                let creature = |r| {
                    let o = self.ref_objects(r, s).first().copied()?;
                    let there = self.obj(o).zone == Zone::Battlefield;
                    (there && self.chars(o).is(CardType::Creature)).then_some(o)
                };
                let mut events = vec![];
                if let (Some(a), Some(b)) = (creature(a), creature(b)) {
                    let hit = |source: ObjId, target: ObjId, times: i32| {
                        let amount = self.chars(source).power.unwrap_or(0).max(0) * times;
                        let (target, amount) = (target.into(), amount as u32);
                        Event::Damage { source, target, amount, combat: false }
                    };
                    let fights = |o: ObjId| {
                        let player = self.obj(o).controller.unwrap_or(you);
                        Event::Did { act: Act::Fight, player, what: vec![o], amount: 1, to: None }
                    };
                    events.extend(if a == b {
                        vec![hit(a, a, 2), fights(a)]
                    } else {
                        vec![hit(a, b, 1), hit(b, a, 1), fights(a), fights(b)]
                    });
                    events.retain(|e| !matches!(e, Event::Damage { amount: 0, .. }));
                }
                self.go_on(f, events);
            }
            // All of it or nothing. [CR 701.12a, 701.12g]
            Effect::ExchangeNumbers(a, b) => {
                let now = |n: &Number| match n {
                    Number::Life(r) => {
                        let p = self.ref_players(r, s).first().copied()?;
                        Some((p.into(), self.player(p).life))
                    }
                    Number::Power(r) | Number::Toughness(r) => {
                        let o = self.ref_objects(r, s).first().copied()?;
                        let c = self.chars(o);
                        let v = if matches!(n, Number::Power(_)) { c.power } else { c.toughness };
                        Some((o.into(), v?))
                    }
                };
                let becomes = |n: &Number, who: Entity, to: i32| match (n, who) {
                    (_, Entity::Player(p)) => self.life_becomes(p, to).into_iter().collect(),
                    (_, Entity::Object(o)) => {
                        let to = Some(Value::N(to));
                        let does = match n {
                            Number::Power(_) => Modify::Base { power: to, toughness: None },
                            _ => Modify::Base { power: None, toughness: to },
                        };
                        self.begin_lasting(vec![o], &[does], &Until::Forever, s)
                    }
                };
                let mut events = vec![];
                if let (Some((x, old_a)), Some((y, old_b))) = (now(a), now(b)) {
                    events.extend(becomes(a, x, old_b));
                    events.extend(becomes(b, y, old_a));
                }
                if events.iter().any(|e| self.cant_happen(e)) {
                    events.clear();
                }
                self.go_on(f, events);
            }
            // [CR 701.12d, 701.12f]
            Effect::Own { who, what } => {
                let events = self.own(who, what, s);
                self.go_on(f, events);
            }
            Effect::ExchangeCards { what, from, with, in_zone } => {
                let cards = |r, z: &Zone| {
                    let mut v = self.ref_objects(r, s);
                    v.retain(|o| self.obj(*o).zone == *z);
                    v
                };
                let (a, b) = (cards(what, from), cards(with, in_zone));
                let mut owners: Vec<_> = a.iter().chain(&b).map(|o| self.obj(*o).owner).collect();
                owners.dedup();
                let to = |v: Vec<ObjId>, z: Zone| {
                    v.into_iter().map(move |o| simple_move(o, z, MoveCause::Effect))
                };
                // What takes the place of something attached is attached there instead.
                // [CR 701.12e, 702.65b]
                let host = match a[..] {
                    [a] if *from == Zone::Battlefield => self.obj(a).attached,
                    _ => None,
                };
                let yours = a.iter().all(|a| self.obj(*a).controller.is_none_or(|p| p == you));
                let fits = |b: &ObjId| host.is_none_or(|h| self.can_attach(*b, h, you));
                let possible = owners.len() <= 1
                    && yours
                    && b.iter().all(fits)
                    && (*from != Zone::Battlefield || a.len() == b.len());
                let mut events: Vec<_> = to(a, *in_zone).collect();
                events.extend(b.into_iter().map(|o| {
                    let there = *from == Zone::Battlefield;
                    Event::Move(Move {
                        attached: host,
                        controller: there.then_some(you),
                        ..Move::new(o, *from, MoveCause::Effect)
                    })
                }));
                if !possible {
                    events.clear();
                }
                self.go_on(f, events);
            }
            Effect::DoubleCounters { on, kind } => {
                let mut events = vec![];
                for on in self.refs(on, s) {
                    let all = match on {
                        Entity::Player(p) => &self.player(p).counters,
                        Entity::Object(o) => &self.obj(o).counters,
                    };
                    let all = all.iter().filter(|(k, _)| kind.as_ref().is_none_or(|x| x == *k));
                    events.extend(all.filter_map(|(k, n)| put_counters(on, k, *n, you)));
                }
                self.go_on(f, events);
            }
            // The active player draws all of theirs first. [CR 121.2, 121.2c]
            // One after another, to know which cards were drawn. [CR 121.6c, 614.11b]
            Effect::Draw { who, count, slot: Some(slot) } => {
                let mut going = false;
                let mut left = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::DrawOrder(mut left) => {
                        let who: Vec<_> = left.iter().map(|d| d.0).collect();
                        let i = self.who_goes_first(&who).unwrap_or(0);
                        left[..=i].rotate_right(1);
                        going = true;
                        left
                    }
                    Doing::Drawing(mut left) => {
                        // [CR 121.2a]
                        let settled = self.committed.iter().filter_map(|e| match e {
                            Event::DrawCards { player, count } => Some((*player, *count, true)),
                            _ => None,
                        });
                        left.splice(0..0, settled.collect::<Vec<_>>());
                        let drawn = self.committed.iter().filter_map(|e| match e {
                            Event::Move(m) if m.cause == MoveCause::Draw => m.became,
                            _ => None,
                        });
                        let drawn: Vec<_> = drawn.map(Entity::Object).collect();
                        f.scope.slots.entry(slot.clone()).or_default().extend(drawn);
                        left
                    }
                    _ => {
                        f.scope.slots.insert(slot.clone(), vec![]);
                        let s = &f.scope;
                        let all = self.in_turn_order(self.ref_players(who, s)).into_iter();
                        let n = |p| self.value(count, s, Some(Entity::Player(p))).max(0) as u32;
                        all.map(|p| (p, n(p), false)).collect::<Vec<_>>()
                    }
                };
                left.retain(|(_, n, _)| *n > 0);
                if !going && left.first().is_some_and(|d| !d.2) && self.may_replace_draws() {
                    let who: Vec<_> = left.iter().map(|d| d.0).collect();
                    if let Err((asked, options)) = self.who_goes_first(&who) {
                        self.frames.push(again(f, Doing::DrawOrder(left)));
                        return self.ask_team(asked, options);
                    }
                }
                let Some((player, count, settled)) = left.first_mut() else {
                    return self.frames.push(Frame::Run(f));
                };
                let (player, count) = (*player, std::mem::replace(count, *count - 1));
                if *settled || !self.may_change_draws() {
                    *settled = true;
                    self.frames.push(again(f, Doing::Drawing(left)));
                    self.propose(vec![Event::Draw { player }]);
                } else {
                    left.remove(0);
                    self.frames.push(again(f, Doing::Drawing(left)));
                    self.propose(vec![Event::DrawCards { player, count }]);
                }
            }
            Effect::Draw { who, count, slot: None } => {
                let who = self.in_turn_order(self.ref_players(who, s));
                let n = |p| self.value(count, s, Some(Entity::Player(p))).max(0) as u32;
                let draws = who.into_iter().map(|p| (p, n(p))).filter(|d| d.1 > 0).collect();
                self.frames.push(Frame::Run(f));
                self.frames.push(Frame::TeamDraws(draws));
            }
            // Chosen in turn order, then all at once. [CR 101.4, 608.2e, 701.9b, 701.21a]
            Effect::Discard { who, count, .. } | Effect::Sacrifice { who, count, .. } => {
                let sacrificed = match effect {
                    Effect::Sacrifice { what, .. } => Some(what),
                    _ => None,
                };
                let (mut left, mut chosen, mut order) = match &f.doing {
                    Doing::Choosing { left, chosen, order } => {
                        (left.clone(), chosen.clone(), *order)
                    }
                    _ => {
                        let all = self.in_turn_order(self.ref_players(who, s));
                        (all, vec![], TeamOrder::Open)
                    }
                };
                if order == TeamOrder::Settled
                    && let Some(v) = self.take_objects()
                {
                    chosen.extend(v);
                    left.remove(0);
                    order = TeamOrder::Open;
                }
                // Whether they have to choose, as far as everybody can see.
                let chooses = |g: &Game, p: PlayerId| {
                    let n = g.value(count, s, Some(Entity::Player(p))).max(0) as usize;
                    let all = match effect {
                        Effect::Discard { these: Some(_), .. }
                        | Effect::Discard { random: true, .. } => 0,
                        Effect::Discard { .. } => g.player(p).hand.len(),
                        _ => {
                            let what = sacrificed.expect("it is one of these two");
                            let fits = |o: &ObjId| {
                                g.has_qualities(Entity::Object(*o), what, s) && !g.is_moving(*o)
                            };
                            g.controlled_by(p).filter(fits).count()
                        }
                    };
                    n > 0 && all > n
                };
                while let Some(&p) = left.first() {
                    if order != TeamOrder::Settled && chooses(self, p) {
                        if let Err((asked, options)) =
                            self.settle_first(&mut left, &mut order, chooses)
                        {
                            self.frames.push(again(f, Doing::Choosing { left, chosen, order }));
                            return self.ask_team(asked, options);
                        }
                        continue;
                    }
                    order = TeamOrder::Settled;
                    let from: Vec<ObjId> = match sacrificed {
                        Some(what) => self
                            .controlled_by(p)
                            .filter(|o| self.has_qualities(Entity::Object(*o), what, s))
                            .filter(|o| !self.is_moving(*o))
                            .collect(),
                        None => {
                            let hand = self.player(p).hand.iter().copied();
                            let Effect::Discard { what, .. } = effect else { unreachable!() };
                            hand.filter(|o| self.has_qualities((*o).into(), what, s)).collect()
                        }
                    };
                    let n = self.value(count, s, Some(Entity::Player(p))).max(0) as usize;
                    // [CR 701.9b]
                    let mut from = from;
                    match effect {
                        Effect::Discard { these: Some(r), .. } => {
                            let these = self.ref_objects(r, s);
                            chosen.extend(from.into_iter().filter(|o| these.contains(o)));
                            left.remove(0);
                            order = TeamOrder::Open;
                            continue;
                        }
                        Effect::Discard { random: true, .. } => {
                            self.rng.shuffle(&mut from);
                            from.truncate(n);
                        }
                        _ => {}
                    }
                    if from.len() > n && n > 0 {
                        let from = from.into_iter().map(Entity::Object).collect();
                        self.frames.push(again(f, Doing::Choosing { left, chosen, order }));
                        let reason = match sacrificed {
                            Some(_) => Reason::Sacrifice,
                            None => Reason::Discard,
                        };
                        let kind = Kind::Select { from, min: n, max: n, ordered: false };
                        return self.ask(p, reason, kind);
                    }
                    // As much as possible. [CR 101.3, 609.3]
                    if n > 0 {
                        chosen.extend(from);
                    }
                    left.remove(0);
                    order = TeamOrder::Open;
                }
                f.doing = Doing::Nothing;
                if let Effect::Sacrifice { slot: Some(slot), .. } = effect {
                    let v = chosen.iter().map(|o| Entity::Object(*o)).collect();
                    f.scope.slots.insert(slot.clone(), v);
                }
                let cause = match sacrificed {
                    Some(_) => MoveCause::Sacrifice,
                    None => MoveCause::Discard,
                };
                if let Effect::Discard { slot: Some(slot), .. } = effect {
                    f.scope.slots.remove(slot);
                    f.doing = Doing::Discarded(slot.clone());
                }
                let mut events: Vec<_> =
                    chosen.iter().map(|o| simple_move(*o, Zone::Graveyard, cause)).collect();
                // The source does it only while it is there. [CR 702.110b]
                if let Effect::Sacrifice { act: Some(act), .. } = effect
                    && let Some(to) = chosen.first().copied()
                    && self.present(f.scope.source).is_some()
                {
                    let (what, amount) = (vec![f.scope.source], chosen.len() as u32);
                    let did = Event::Did { act: *act, player: you, what, amount, to: Some(to) };
                    events.push(did);
                }
                self.go_on(f, events);
            }
            Effect::Destroy(what) | Effect::DestroyForGood(what) => {
                let by = match effect {
                    Effect::Destroy(_) => DestroyedBy::Effect,
                    _ => DestroyedBy::ForGood,
                };
                let on_battlefield = |o: &ObjId| self.obj(*o).zone == Zone::Battlefield;
                let v = self.ref_objects(what, s).into_iter().filter(on_battlefield);
                let events = v.map(|obj| Event::Destroy { obj, by }).collect();
                self.go_on(f, events);
            }
            Effect::Move {
                what,
                to,
                still,
                bottom,
                nth,
                random,
                under,
                tied_to,
                tapped,
                attached,
                combat,
                being,
                face_down,
                transformed,
                remembers,
                counters,
                slot,
            } => {
                let tied = tied_to.as_ref().and_then(|r| self.ref_objects(r, s).first().copied());
                let joins = self.joins(combat.as_ref(), s);
                let number =
                    |(kind, n): &(CounterKind, Value)| (kind.clone(), self.count(n, s) as u32);
                let with: Counters = counters.iter().map(number).collect();
                let mut v = self.ref_objects(what, s);
                let host = attached.as_ref().map(|r| self.refs(r, s).first().copied());
                if host == Some(None) {
                    v.retain(|o| !self.chars(*o).is_aura()); // [CR 303.4i]
                }
                if *random {
                    self.shufflers[you.index()].shuffle(&mut v);
                }
                let events: Vec<_> = v
                    .into_iter()
                    // An ability can't go anywhere. Neither can an instant or sorcery
                    // enter the battlefield. [CR 400.4a, 304.4, 307.4]
                    .filter(|o| !matches!(self.obj(*o).kind, ObjKind::Ability(_)))
                    // Face down, it is something else. [CR 708.3]
                    .filter(|o| {
                        *to != Zone::Battlefield
                            || face_down.is_some()
                            || *transformed
                            || self.chars(*o).types.is_permanent()
                    })
                    // Only what has such a face can enter transformed. [CR 712.11a, 712.11b]
                    .filter(|o| {
                        !transformed || self.back(*o).is_some_and(|c| c.types.is_permanent())
                    })
                    .map(|obj| {
                        // [CR 110.2a]
                        let controller = match under {
                            Under::You => you,
                            Under::Owner => self.obj(obj).owner,
                        };
                        Event::Move(Move {
                            bottom: *bottom,
                            nth: *nth,
                            random: *random,
                            tapped: *tapped,
                            counters: with.clone(),
                            attached: host.flatten(),
                            tied,
                            being: self
                                .begin_lasting(vec![obj], being, &Until::Forever, s)
                                .into_iter()
                                .find_map(
                                    |e| if let Event::Lasting(e) = e { Some(e) } else { None },
                                )
                                .filter(|_| !being.is_empty()),
                            joins: joins.filter(|_| *to == Zone::Battlefield),
                            controller: (*to == Zone::Battlefield).then_some(controller),
                            by: Some(you),
                            face_down: face_down.as_ref().map(|f| self.put_face_down(f, *to, s)),
                            shown: s.shown.contains(&obj),
                            remembers: remembers
                                .iter()
                                .map(|x| (x.clone(), s.slots.get(x).cloned().unwrap_or_default()))
                                .collect(),
                            side: u8::from(*transformed),
                            ..Move::new(
                                obj,
                                *to,
                                if *still { MoveCause::Followed } else { MoveCause::Effect },
                            )
                        })
                    })
                    .collect();
                if events.is_empty() {
                    if let Some(slot) = slot {
                        f.scope.slots.insert(slot.clone(), vec![]);
                    }
                    return self.frames.push(Frame::Run(f));
                }
                // [CR 701.40e, 701.58e]
                let from_library = |e: &Event| matches!(e, Event::Move(m) if self.obj(m.obj).zone == Zone::Library);
                let by_one = face_down.as_ref().is_some_and(|f| f.manifest || f.cloak)
                    && events.len() > 1
                    && events.iter().all(from_library);
                if by_one {
                    let mut events = events;
                    let first = events.remove(0);
                    f.doing = Doing::OneByOne(events, vec![], slot.clone());
                    return self.go_on(f, vec![first]);
                }
                f.doing = Doing::Store(slot.clone());
                self.go_on(f, events);
            }
            Effect::TurnFaceDown(what) => {
                let v = self.ref_objects(what, s).into_iter();
                let events = v.filter(|o| self.can_turn_down(*o));
                let events = events.map(|obj| Event::TurnFaceDown { obj }).collect();
                self.go_on(f, events);
            }
            Effect::TurnFaceUp(what) => {
                let v = self.ref_objects(what, s).into_iter();
                let events = v.filter_map(|o| self.turning_up(o)).collect();
                self.go_on(f, events);
            }
            Effect::Transform(what) => {
                let v = self.ref_objects(what, s).into_iter();
                let v = v.filter(|o| self.can_transform(*o) && !self.has_since_turned(*o, f.obj));
                let events = v.map(|obj| Event::Transform { obj }).collect();
                self.go_on(f, events);
            }
            // [CR 303.4j, 701.3a, 701.3b]
            Effect::Attach { what, to, as_creature } => {
                let hosts = self.refs(to, s);
                let one = self.ref_objects(what, s).first().copied();
                let mut host = hosts.first().copied();
                // It can be attached to only one of them. [CR 303.4d]
                if let (Some(obj), [_, _, ..]) = (one, &hosts[..]) {
                    let you = self.obj(obj).controller.unwrap_or(s.you);
                    let able = hosts.into_iter().filter(|h| self.can_attach(obj, *h, you));
                    let from: Vec<_> = able.collect();
                    if from.len() < 2 {
                        host = from.first().copied();
                    } else if let Some(v) = self.take_entities() {
                        host = v.first().copied();
                    } else {
                        let doing = Doing::Choosing {
                            left: vec![],
                            chosen: vec![],
                            order: TeamOrder::Settled,
                        };
                        self.frames.push(again(f, doing));
                        let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                        return self.ask_about(you, Reason::Enchant, kind, Some(obj));
                    }
                }
                let can = |obj: &ObjId| {
                    let o = self.obj(*obj);
                    let you = o.controller.unwrap_or(o.owner);
                    o.zone == Zone::Battlefield
                        && o.attached != host
                        && host.is_some_and(|h| {
                            // [CR 702.6e]
                            let c = self.chars(*obj);
                            let equips = c.is_a("Equipment") && !c.is(CardType::Creature);
                            self.can_attach(*obj, h, you) || *as_creature && equips
                        })
                };
                let v = self.ref_objects(what, s).into_iter().filter(can);
                let events =
                    v.map(|obj| Event::Attach { obj, to: host.unwrap(), from: None }).collect();
                self.go_on(f, events);
            }
            Effect::ForEach { what, slot, does } => {
                let mut each = self.refs(what, s);
                each.sort_by_key(|e| match e {
                    Entity::Player(p) => self.apnap().position(|q| q == *p),
                    Entity::Object(_) => None,
                });
                f.blocks.push(Block::for_each(does.clone(), slot.clone(), each));
                self.frames.push(Frame::Run(f));
            }
            Effect::Act { act, who, what, count, kind, slot } => {
                let events = self.acts((*act, who, what, count, *kind), s);
                if !events.is_empty() {
                    f.doing = Doing::Acting(*act, slot.clone());
                }
                self.go_on(f, events);
            }
            Effect::NoLonger { what, is } => {
                let mut v = self.ref_objects(what, s);
                v.retain(|o| self.chars(*o).designations.contains(*is));
                let events = v.into_iter().map(|obj| Event::NoLonger { obj, is: *is }).collect();
                self.go_on(f, events);
            }
            Effect::Did { act, who, what, count, to } => {
                let to = to.as_ref().and_then(|r| self.refs(r, s).first()?.object());
                // Even if it has left since. [CR 701.44b, 701.50b]
                let what = what.as_ref().map(|r| self.refs(r, s)).unwrap_or_default();
                let what: Vec<_> = what.into_iter().filter_map(Entity::object).collect();
                let amount = self.value(count, s, None).max(0) as u32;
                let players = self.ref_players(who, s).into_iter();
                // Attractions are visited together, but one by one for what triggers on it.
                // [CR 701.52a]
                let what = match act {
                    Act::Visit => what.into_iter().map(|o| vec![o]).collect(),
                    _ => vec![what],
                };
                let done = |player| {
                    let each = what.iter().cloned();
                    each.map(move |what| Event::Did { act: *act, player, what, amount, to })
                };
                let events = players.flat_map(done).collect();
                self.go_on(f, events);
            }
            Effect::ExileUntil { who, until, slot, all } => {
                let Some(p) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let (mut done, begun) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Digging(v) => (v, true),
                    _ => (vec![], false),
                };
                let new = self.committed.iter().filter(|_| begun).find_map(|e| match e {
                    Event::Move(Move { became, .. }) => became.map(Entity::Object),
                    _ => None,
                });
                done.extend(new);
                let found = new.filter(|e| self.has_qualities(*e, until, s));
                let top = self.player(p).library.last().copied();
                match top.filter(|_| found.is_none() && (new.is_some() || !begun)) {
                    Some(card) => {
                        self.frames.push(again(f, Doing::Digging(done)));
                        let m =
                            Move { by: Some(p), ..Move::new(card, Zone::Exile, MoveCause::Effect) };
                        self.propose(vec![Event::Move(m)]);
                    }
                    None => {
                        f.scope.slots.insert(slot.clone(), found.into_iter().collect());
                        f.scope.slots.insert(all.clone(), done);
                        self.frames.push(Frame::Run(f));
                    }
                }
            }
            // [CR 701.3d]
            Effect::Unattach(what) => {
                let mut v = self.ref_objects(what, s);
                v.retain(|o| self.obj(*o).attached.is_some());
                let events = v.into_iter().map(|obj| Event::Unattach { obj, from: None });
                self.go_on(f, events.collect());
            }
            Effect::Heal(what) => {
                let mut v = self.ref_objects(what, s);
                v.retain(|o| self.obj(*o).damage > 0);
                let events = v.into_iter().map(|obj| Event::Heal { obj }).collect();
                self.go_on(f, events);
            }
            // [CR 701.38a, 701.38d]
            Effect::Vote(ballot) => {
                let (mut left, mut votes) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Voting(left, votes) => (left, votes),
                    _ => {
                        // [CR 801.10]
                        let mut all: Vec<_> = self
                            .apnap()
                            .filter(|p| self.reaches(you, s.source, (*p).into()))
                            .collect();
                        let first = all.iter().position(|p| *p == you).unwrap_or(0);
                        all.rotate_left(first);
                        (all, vec![])
                    }
                };
                let on: Vec<ObjId> = match ballot {
                    Ballot::Words(_) => vec![],
                    Ballot::Objects { what, .. } => {
                        self.find(what, s).into_iter().filter_map(Entity::object).collect()
                    }
                };
                let n = if let Ballot::Words(v) = ballot { v.len() } else { on.len() };
                while n > 0
                    && let Some(&p) = left.first()
                {
                    let more =
                        self.working(&[Has::MoreVotes]).filter(|w| w.you == p).filter_map(|w| {
                            match w.ability {
                                Ability::MoreVotes { may } => Some(*may),
                                _ => None,
                            }
                        });
                    let (may, must): (Vec<bool>, _) = more.partition(|may| *may);
                    let cast = votes.iter().filter(|(q, _)| *q == p).count();
                    if cast > must.len() + may.len() {
                        left.remove(0);
                        continue;
                    }
                    // [CR 801.5a, 801.5b]
                    let mut near: Vec<_> = (0..n).collect();
                    near.retain(|i| {
                        on.get(*i).is_none_or(|o| self.reaches(p, s.source, (*o).into()))
                    });
                    if near.is_empty() {
                        left.remove(0);
                        continue;
                    }
                    let vote = |i: usize| on.get(i).map_or(Choice::Mode(i), |o| Choice::Object(*o));
                    let mut options: Vec<_> = near.iter().map(|i| vote(*i)).collect();
                    if cast > must.len() {
                        options.push(Choice::Done);
                    }
                    match self.take_choice() {
                        Some(i) if i < near.len() => votes.push((p, near[i])),
                        Some(_) => drop(left.remove(0)),
                        None => {
                            let about = Some(s.source);
                            self.frames.push(again(f, Doing::Voting(left, votes)));
                            let kind = Kind::Choose { options, reverses: None };
                            return self.ask_about(p, Reason::Vote, kind, about);
                        }
                    }
                }
                let of = |i: usize| votes.iter().filter(|v| v.1 == i).count();
                match ballot {
                    Ballot::Words(v) => {
                        for (i, word) in v.iter().enumerate() {
                            let who = votes.iter().filter(|v| v.1 == i).map(|v| v.0.into());
                            f.scope.slots.insert(word.clone(), who.collect());
                            f.scope.numbers.insert(word.clone(), of(i) as i32);
                        }
                    }
                    Ballot::Objects { slot, .. } => {
                        let most = (0..n).map(of).max().filter(|m| *m > 0);
                        let won = (0..n).filter(|i| Some(of(*i)) == most);
                        f.scope.slots.insert(slot.clone(), won.map(|i| on[i].into()).collect());
                    }
                }
                self.frames.push(Frame::Run(f));
            }
            // One player after another. [CR 701.55a, 701.55b, 701.55d]
            Effect::VillainousChoice { who, slot, options, now: false } => {
                let mut who = self.ref_players(who, s);
                who.sort_by_key(|p| self.apnap().position(|q| q == *p));
                let one = |now| Effect::VillainousChoice {
                    who: Ref::Slot(slot.clone()),
                    slot: slot.clone(),
                    options: options.clone(),
                    now,
                };
                // For each of several: the same for one of them, who is in the slot.
                if let [p] = who[..]
                    && f.scope.slots.get(slot).is_some_and(|v| *v == [p.into()])
                {
                    f.doing = Doing::Facing(Box::new(one(true)));
                    let (act, player) = (Act::VillainousChoice, p);
                    self.go_on(
                        f,
                        vec![Event::Do { act, player, what: vec![], amount: 1, kind: None }],
                    );
                } else {
                    let each = who.into_iter().map(Entity::Player).collect();
                    f.blocks.push(Block::for_each([one(false)].into(), slot.clone(), each));
                    self.frames.push(Frame::Run(f));
                }
            }
            Effect::VillainousChoice { who, options, .. } => {
                let Some(p) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let Some(i) = self.take_choice() else {
                    let about = Some(s.source);
                    let options = (0..options.len()).map(Choice::Mode).collect();
                    self.frames.push(again(f, Doing::Nothing));
                    let kind = Kind::Choose { options, reverses: None };
                    return self.ask_about(p, Reason::VillainousChoice, kind, about);
                };
                f.blocks.push(Block::new(options[i].clone()));
                self.frames.push(Frame::Run(f));
            }
            Effect::OneMoreOfEach(on) => {
                // Only one player of a team gets another poison counter. [CR 701.34b]
                let poisoned = |p: &PlayerId| self.counters_on((*p).into(), &POISON) > 0;
                let who: Vec<_> = self.ref_players(on, s).into_iter().filter(poisoned).collect();
                let poisoned_players = who.clone();
                let doing = std::mem::replace(&mut f.doing, Doing::Nothing);
                let who = match self.one_per_team(who, Some(you), doing) {
                    // They don't share them against an archenemy. [CR 904.13c]
                    _ if !self.config.shares_poison() => poisoned_players,
                    Ok(who) => who,
                    Err((chosen, asked, options)) => {
                        self.frames.push(again(f, Doing::OnePerTeam(chosen)));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(asked, Reason::OneOfTeam, kind);
                    }
                };
                let mut events = vec![];
                for on in self.refs(on, s) {
                    let kinds: Vec<_> = match on {
                        Entity::Player(p) => self.player(p).counters.keys().cloned().collect(),
                        Entity::Object(o) => self.obj(o).counters.keys().cloned().collect(),
                    };
                    let gets = |k: &&CounterKind| {
                        **k != *POISON || on.player().is_none_or(|p| who.contains(&p))
                    };
                    let kinds = kinds.iter().filter(gets);
                    events.extend(kinds.filter_map(|k| put_counters(on, k, 1, you)));
                }
                self.go_on(f, events);
            }
            Effect::Note { what, slot } => {
                let v = self.refs(what, s);
                f.scope.slots.insert(slot.clone(), v);
                self.frames.push(Frame::Run(f));
            }
            // [CR 611.2, 611.2c, 611.2d]
            Effect::Lasting { what, does, until, end } => {
                let on = self.ref_objects(what, s);
                let mut events = self.begin_lasting(on, does, until, s);
                for e in &mut events {
                    if let Event::Lasting(e) = e {
                        e.end.clone_from(end);
                    }
                }
                self.go_on(f, events);
            }
            Effect::Rules { rules, until, each } => {
                let begin = |s: &Scope| self.begin_rules(rules, &[], None, until, s);
                let events = match each {
                    None => begin(s),
                    Some(r) => {
                        let each = self.refs(r, s).into_iter();
                        each.flat_map(|e| begin(&s.about(e))).collect()
                    }
                };
                self.go_on(f, events);
            }
            // [CR 701.19a]
            Effect::Regenerate(what) => {
                let rules = [Ability::Replace(REGENERATE.clone())];
                let begin = |o: ObjId| {
                    self.begin_rules(&rules, &[], None, &Until::EndOfTurn, &s.about(o.into()))
                };
                let events = self.ref_objects(what, s).into_iter().flat_map(begin).collect();
                self.go_on(f, events);
            }
            Effect::ChooseSource { what, slot } => {
                let from = self.damage_sources(what, s);
                match self.take_entities() {
                    _ if from.is_empty() => {
                        f.scope.slots.insert(slot.clone(), vec![]);
                    }
                    Some(v) => {
                        f.scope.slots.insert(slot.clone(), v);
                    }
                    None => {
                        self.frames.push(again(f, Doing::Nothing));
                        let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                        return self.ask(you, Reason::DamageSource, kind);
                    }
                }
                self.frames.push(Frame::Run(f));
            }
            Effect::NextSpell { what, does, rules, until } => {
                let events = self.begin_rules(rules, does, Some(what), until, s);
                self.go_on(f, events);
            }
            Effect::BecomeCopy { what, of, except, until } => {
                let this = self.running_ability(&f);
                // As it last was, if it has left. [CR 608.2h]
                let of = self.refs(of, s).into_iter().find_map(Entity::object);
                let mut events = vec![];
                for id in of.map(|_| self.ref_objects(what, s)).unwrap_or_default() {
                    let copy =
                        self.copy_of(of.expect("just asked"), except, s, (Some(id), this.as_ref()));
                    for mut e in self.begin_lasting(vec![id], &[], until, s) {
                        if let Event::Lasting(e) = &mut e {
                            e.becomes = Some(Arc::new(copy.clone()));
                        }
                        events.push(e);
                    }
                }
                self.go_on(f, events);
            }
            // [CR 612.1, 612.2]
            Effect::ChangeText { what, kinds, to, not, until } => {
                let on = self.ref_objects(what, s);
                if on.is_empty() {
                    return self.frames.push(Frame::Run(f));
                }
                let words = |k: &WordKind| Word::all(*k);
                let choose = |words: &[Word]| {
                    let options = words.iter().map(|w| Choice::Word(*w)).collect();
                    Kind::Choose { options, reverses: None }
                };
                let (from, new) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::OldWord(from) => (from, self.take_choice()),
                    _ => {
                        // A word can't be replaced by itself.
                        let mut all: Vec<_> = kinds.iter().flat_map(words).collect();
                        all.retain(|w| Some(*w) != *to);
                        let Some(i) = self.take_choice() else {
                            self.frames.push(again(f, Doing::Nothing));
                            return self.ask(you, Reason::OldWord, choose(&all));
                        };
                        (all[i], None)
                    }
                };
                let kind = kinds.iter().find(|k| words(k).contains(&from));
                let mut all: Vec<_> = kind.into_iter().flat_map(words).collect();
                all.retain(|w| *w != from && !not.contains(w));
                let Some(to) = to.or(new.map(|i| all[i])) else {
                    self.frames.push(again(f, Doing::OldWord(from)));
                    return self.ask(you, Reason::NewWord, choose(&all));
                };
                let events = self.begin_lasting(on, &[Modify::Reword { from, to }], until, s);
                self.go_on(f, events);
            }
            // All or nothing. [CR 612.5, 701.12a, 701.12h]
            Effect::ExchangeText { what, until } => {
                let mut events = vec![];
                if let [a, b] = self.ref_objects(what, s)[..]
                    && a != b
                    && [a, b].iter().all(|o| self.present(*o).is_some())
                {
                    let texts = self.texts_of(&[a, b]);
                    for (obj, text) in [b, a].into_iter().zip(texts) {
                        events.extend(self.begin_lasting(
                            vec![obj],
                            &[Modify::Text(text)],
                            until,
                            s,
                        ));
                    }
                }
                self.go_on(f, events);
            }
            // [CR 701.12a, 701.12b]
            Effect::ExchangeControl { what, slot } => {
                let what = self.ref_objects(what, s);
                let there = |o: &ObjId| self.present(*o).and_then(|o| o.controller);
                let mut events = vec![];
                if let [a, b] = what[..]
                    && let (Some(p), Some(q)) = (there(&a), there(&b))
                    && p != q
                {
                    for (obj, to) in [(a, q), (b, p)] {
                        let mut s = s.clone();
                        s.slots.insert("to".into(), vec![to.into()]);
                        let does = [Modify::Control(Ref::Slot("to".into()))];
                        events.extend(self.begin_lasting(vec![obj], &does, &Until::Forever, &s));
                    }
                }
                if let Some(slot) = slot {
                    let done = if events.is_empty() { vec![] } else { what };
                    let done = done.into_iter().map(Entity::Object).collect();
                    f.scope.slots.insert(slot.clone(), done);
                }
                self.go_on(f, events);
            }
            Effect::CopyCard { what, to, slot } => {
                // If it says where the copy is, the object itself may have left. [CR 702.192a]
                let cards = match to {
                    Some(_) => self.refs(what, s).into_iter().filter_map(Entity::object).collect(),
                    None => self.ref_objects(what, s),
                };
                let cards = cards.into_iter();
                let one = |card| Event::CopyCard { card, by: you, to: *to, became: None };
                let events = cards.map(one).collect();
                f.doing = Doing::Store(Some(slot.clone()));
                self.go_on(f, events);
            }
            // [CR 707.13]
            Effect::CopyNamedCard { name, slot } => {
                let card = match self.chosen(name, s) {
                    Some(Chosen::Named(name)) => self.oracle(name),
                    _ => None,
                };
                let made = card.map(|card| Event::CopyNamedCard { card, by: you, became: None });
                f.doing = Doing::Store(Some(slot.clone()));
                self.go_on(f, made.into_iter().collect());
            }
            Effect::FlipCoin { .. }
            | Effect::RollDice { .. }
            | Effect::RollPlanarDie { .. }
            | Effect::RerollStored => {
                let doing = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Chance(c) => Some(c),
                    _ => None,
                };
                let mut scope = f.scope.clone();
                let next = self.step_chance(effect, doing, &mut scope);
                f.scope = scope;
                match next {
                    Next::Done => self.frames.push(Frame::Run(f)),
                    Next::Propose(events, c) => {
                        self.frames.push(again(f, Doing::Chance(c)));
                        self.propose(events);
                    }
                    Next::Ask(player, reason, kind, c) => {
                        self.frames.push(again(f, Doing::Chance(c)));
                        self.ask(player, reason, kind);
                    }
                    // If they don't manage to pay, they haven't tried. [CR 706.2a]
                    Next::Pay { player, cost, scope, unpaid, mut paid } => {
                        self.frames.push(again(f.clone(), Doing::Chance(unpaid)));
                        paid.before = Some(self.snapshot());
                        let paid = again(f, Doing::Chance(Chance::Dice(paid)));
                        *self.frames.last_mut().expect("just pushed") = paid;
                        self.pay(player, &cost, *scope);
                    }
                    Next::GoBack(before) => self.go_back_to(before),
                }
            }
            Effect::Piles { what, by, chooser, slot, other } => {
                let who = self.choosers(by, s);
                if who.len() > 1 {
                    // You choose which of them.
                    let slot: Slot = "#by".into();
                    let from = vec![crate::card::Filter::Among(by.clone())];
                    let one = || Value::N(1);
                    let choose = Effect::Choose {
                        who: Ref::You,
                        from,
                        min: one(),
                        max: one(),
                        ordered: false,
                        random: false,
                        slot: slot.clone(),
                    };
                    let mut piles = effect.clone();
                    if let Effect::Piles { by, .. } = &mut piles {
                        *by = Ref::Slot(slot);
                    }
                    f.blocks.push(Block::new([choose, piles].into()));
                    return self.frames.push(Frame::Run(f));
                }
                let all = self.refs(what, s);
                let first = |g: &Game, r| g.choosers(r, s).first().copied();
                let (Some(by), Some(chooser), false) =
                    (first(self, by), first(self, chooser), all.is_empty())
                else {
                    f.scope.slots.insert(slot.clone(), vec![]);
                    f.scope.slots.insert(other.clone(), vec![]);
                    return self.frames.push(Frame::Run(f));
                };
                if let Doing::Piles(piles) = &f.doing {
                    let Some(n) = self.take_choice() else {
                        let piles = piles.clone();
                        self.frames.push(again(f, Doing::Piles(piles)));
                        let options = vec![Choice::Pile(0), Choice::Pile(1)];
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(chooser, Reason::ChoosePile, kind);
                    };
                    let [a, b] = piles.clone();
                    let (chosen, rest) = if n == 0 { (a, b) } else { (b, a) };
                    f.scope.slots.insert(slot.clone(), chosen);
                    f.scope.slots.insert(other.clone(), rest);
                    f.doing = Doing::Nothing;
                    return self.frames.push(Frame::Run(f));
                }
                let Some(v) = self.take_entities() else {
                    self.frames.push(again(f, Doing::Nothing));
                    let (min, max) = (0, all.len());
                    let kind = Kind::Select { from: all, min, max, ordered: false };
                    return self.ask(by, Reason::Separate, kind);
                };
                // Each is in one of them, in the order in which they were. [CR 700.3a, 700.3c]
                let piles = all.into_iter().partition(|e| v.contains(e));
                self.frames.push(again(f, Doing::Piles(piles.into())));
            }
            Effect::PutSticker { slot, .. } => {
                let doing = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Sticking(d) => Some(d),
                    _ => None,
                };
                match self.step_sticker(effect, doing, s) {
                    stickers::Next::Ask(player, reason, kind, doing) => {
                        let doing = doing.map_or(Doing::Nothing, Doing::Sticking);
                        self.frames.push(again(f, doing));
                        self.ask(player, reason, kind);
                    }
                    stickers::Next::Done(put) => {
                        if let Some(slot) = slot {
                            let on = put.iter().map(|(o, ..)| Entity::Object(*o)).collect();
                            f.scope.slots.insert(slot.clone(), on);
                            let which = put.map_or(-1, |(_, n, _)| n as i32);
                            f.scope.numbers.insert(slot.clone(), which);
                        }
                        let events = put.map(|on| self.put_sticker(effect, you, on));
                        self.go_on(f, events.unwrap_or_default());
                    }
                }
            }
            // [CR 706.3a]
            Effect::Table { of, rows } => {
                let n = self.value(of, s, None);
                let hit = rows.iter().filter(|r| (r.from..=r.to).contains(&n));
                let does: Vec<_> = hit.map(|r| Block::new(r.does.clone())).collect();
                f.blocks.extend(does);
                self.frames.push(Frame::Run(f));
            }
            // [CR 701.17a, 701.17b]
            Effect::Mill { who, count, slot } => {
                let count = self.count(count, s) as u32;
                let who = self.ref_players(who, s).into_iter();
                let events = who.map(|player| Event::Mill { player, count }).collect();
                if let Some(slot) = slot {
                    f.scope.slots.remove(slot);
                    f.doing = Doing::Milled(slot.clone());
                }
                self.go_on(f, events);
            }
            // [CR 701.20a, 701.20b, 701.20e]
            Effect::Reveal { what, to } => {
                let cards = self.ref_objects(what, s);
                let to = self.ref_players(to, s).into_iter();
                let to = to.fold(PlayerSet::NONE, PlayerSet::and);
                if self.apnap().all(|p| to.contains(p)) {
                    f.scope.shown.extend(&cards);
                }
                self.go_on(f, vec![Event::Reveal { cards, to }]);
            }
            // Also if nothing was put into it. Each time is an event. [CR 701.24c, 701.24d, 701.24f]
            Effect::Shuffle { who, except } => {
                let mut except =
                    except.as_ref().map(|r| self.ref_objects(r, s)).unwrap_or_default();
                // [CR 701.24g]
                let placed = |slot: &str| -> Vec<ObjId> {
                    let v = s.slots.get(slot).into_iter().flatten();
                    v.filter_map(|e| e.object()).collect()
                };
                except.extend(placed(PLACED_ON_TOP));
                let under = placed(PLACED_AT_BOTTOM);
                let one = |player| Event::Shuffle {
                    player,
                    except: except.clone(),
                    under: under.clone(),
                };
                let events = self.ref_players(who, s).into_iter().map(one).collect();
                self.go_on(f, events);
            }
            // Everyone who does it looks first, then they choose in turn.
            // [CR 701.23a, 701.23i, 101.4]
            Effect::Search { who, of, optional, zones, again: same, .. } => {
                let mut now = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Searching(now) => now,
                    _ => {
                        let left = self.ref_players(who, s);
                        Search { left, ..Search::default() }
                    }
                };
                // [CR 805.6]
                let asks = match now.stage {
                    SearchStage::Who => optional.is_some(),
                    SearchStage::Look => true,
                    _ => false,
                };
                if asks
                    && let Err((asked, options)) =
                        self.settle_first(&mut now.left, &mut now.order, |_, _| true)
                {
                    self.frames.push(again(f, Doing::Searching(now)));
                    return self.ask_team(asked, options);
                }
                let whose = match of {
                    Some(r) => self.ref_players(r, s).first().copied(),
                    None => now.left.first().copied(),
                };
                match (now.stage, now.left.first().copied(), whose) {
                    // Nor can they choose to. [CR 101.2, 101.3]
                    // [CR 118.12b, 701.23g]
                    (SearchStage::Who, Some(p), Some(_))
                        if self.searchable(p, zones).is_empty() =>
                    {
                        now.left.remove(0);
                        now.order = TeamOrder::Open;
                        self.frames.push(again(f, Doing::Searching(now)));
                    }
                    (SearchStage::Who, Some(p), Some(_)) => {
                        let yes = match (optional, self.take_yes()) {
                            (None, _) => true,
                            (Some(_), Some(yes)) => yes,
                            (Some(_), None) => {
                                self.frames.push(again(f, Doing::Searching(now)));
                                return self.ask(p, Reason::May, Kind::YesNo);
                            }
                        };
                        now.left.remove(0);
                        now.order = TeamOrder::Open;
                        now.who.extend(yes.then_some(p));
                        self.frames.push(again(f, Doing::Searching(now)));
                    }
                    (SearchStage::Who, ..) => {
                        now.stage = SearchStage::Look;
                        now.left = self.in_turn_order(now.who.clone());
                        now.order = TeamOrder::Open;
                        let events = self.look_through(effect, &now.who, &f.scope);
                        self.frames.push(again(f, Doing::Searching(now)));
                        // [CR 701.23h]
                        if !*same {
                            self.propose(events);
                        }
                    }
                    (SearchStage::Look, Some(p), Some(whose)) => {
                        // What they search if it isn't all of it. [CR 701.23f]
                        for e in &self.committed {
                            if let Event::Search { player, top, .. } = e
                                && *player == p
                                && !*same
                            {
                                let slot = top_of(p);
                                match top {
                                    Some(n) => f.scope.numbers.insert(slot, *n as i32),
                                    None => f.scope.numbers.remove(&slot),
                                };
                            }
                        }
                        let library = self.searchable(p, zones).contains(&Zone::Library);
                        if p == whose && library && !now.own.contains(&p) {
                            now.own.push(p);
                        }
                        self.look(p, whose, effect, now, again(f, Doing::Nothing));
                    }
                    (SearchStage::Find, Some(p), Some(whose)) => {
                        let found = match self.find_cards(p, whose, effect, &f.scope) {
                            Ok(found) => found,
                            Err(kind) => {
                                self.frames.push(again(f, Doing::Searching(now)));
                                return self.ask(p, Reason::Search, *kind);
                            }
                        };
                        now.found.extend(found);
                        now.left.remove(0);
                        now.order = TeamOrder::Open;
                        now.stage = SearchStage::Look;
                        self.frames.push(again(f, Doing::Searching(now)));
                    }
                    (SearchStage::Found, ..) => {
                        let theirs = |o: &ObjId| now.own.contains(&self.obj(*o).owner);
                        let still = |o: &ObjId| {
                            let is = |e: &Event| matches!(e, Event::Find { card, .. } if card == o);
                            !theirs(o) || self.committed.iter().any(is)
                        };
                        let found = now.found.iter().copied().filter(still).collect();
                        self.searched(f, effect, Search { found, ..now });
                    }
                    (_, _, _) if self.may_change_finding() => {
                        let find = |card: &ObjId| {
                            let player = self.obj(*card).owner;
                            now.own.contains(&player).then_some(Event::Find { player, card: *card })
                        };
                        let events: Vec<_> = now.found.iter().filter_map(find).collect();
                        if events.is_empty() {
                            return self.searched(f, effect, now);
                        }
                        now.stage = SearchStage::Found;
                        self.frames.push(again(f, Doing::Searching(now)));
                        self.propose(events);
                    }
                    (_, _, _) => self.searched(f, effect, now),
                }
            }
            // [CR 701.6a]
            Effect::Counter(what) => {
                let on_stack = |o: &ObjId| self.obj(*o).zone == Zone::Stack;
                let v = self.ref_objects(what, s).into_iter().filter(on_stack);
                let events = v.map(|obj| Event::Counter { obj, instead: None }).collect();
                self.go_on(f, events);
            }
            // [CR 614.15, 616.1a]
            Effect::CounterTo { what, to, bottom, under } => {
                let on_stack = |o: &ObjId| self.obj(*o).zone == Zone::Stack;
                let v = self.ref_objects(what, s).into_iter().filter(on_stack);
                let event = |obj| {
                    let controller = match under {
                        Under::You => you,
                        Under::Owner => self.obj(obj).owner,
                    };
                    let instead = Some(Box::new(Move {
                        bottom: *bottom,
                        controller: (*to == Zone::Battlefield).then_some(controller),
                        by: Some(you),
                        ..Move::new(obj, *to, MoveCause::Countered)
                    }));
                    Event::Counter { obj, instead }
                };
                let events = v.map(event).collect();
                self.go_on(f, events);
            }
            // [CR 701.26a, 701.26b]
            Effect::Tap(what) | Effect::Untap(what) => {
                let tap = matches!(effect, Effect::Tap(_));
                let v = self.ref_objects(what, s).into_iter();
                let v = v.filter(|o| {
                    let o = self.obj(*o);
                    o.zone == Zone::Battlefield && o.tapped != tap
                });
                let event = |obj| if tap { Event::Tap { obj } } else { Event::Untap { obj } };
                let events = v.map(event).collect();
                self.go_on(f, events);
            }
            // [CR 122.1, 122.6]
            Effect::PutCounters { kind, count, on, slot } => {
                let slot = slot.clone();
                let mut events = vec![];
                for on in self.refs(on, s).into_iter().filter(|e| self.can_have_counters(*e)) {
                    let count = self.value(count, s, Some(on)).max(0) as u32;
                    events.extend(put_counters(on, kind, count, you));
                }
                if let Some(slot) = slot {
                    f.doing = Doing::Total(slot);
                }
                self.go_on(f, events);
            }
            Effect::RemoveCounters { kind, count, from } => {
                let mut events = vec![];
                for from in self.refs(from, s) {
                    if self.can_have_counters(from) {
                        events.extend(self.taken(from, kind, count, s).map(|(kind, count)| {
                            let by = Some(you);
                            Event::RemoveCounters { from, kind, count, by }
                        }));
                    }
                }
                self.go_on(f, events);
            }
            // Both or neither, also if the other can't get any. [CR 122.5, 614.17d]
            Effect::MoveCounters { kind, count, from, onto } => {
                let here = |r| {
                    let first = self.refs(r, s).into_iter().next();
                    first.filter(|e| self.can_have_counters(*e))
                };
                let mut events = vec![];
                if let (Some(from), Some(onto)) = (here(from), here(onto))
                    && from != onto
                    && self.can_get(onto)
                {
                    for (kind, count) in self.taken(from, kind, count, s) {
                        events.extend(put_counters(onto, &kind, count, you));
                        let by = Some(you);
                        events.push(Event::RemoveCounters { from, kind, count, by });
                    }
                }
                self.go_on(f, events);
            }
            // [CR 122.8, 122.9]
            Effect::SameCounters { kind, of, on } => {
                let mut events = vec![];
                for on in self.refs(on, s).into_iter().filter(|e| self.can_have_counters(*e)) {
                    for of in self.refs(of, s) {
                        for (kind, count) in self.taken(of, kind, &None, s) {
                            events.extend(put_counters(on, &kind, count, you));
                        }
                    }
                }
                self.go_on(f, events);
            }
            // [CR 111.1, 111.2, 111.3]
            Effect::Create {
                who,
                count,
                token,
                tapped,
                attached,
                combat,
                for_each,
                counters,
                slot,
            } => {
                // One for each of several players. [CR 702.116a, 702.141a]
                let each = match combat {
                    None if for_each.is_some() => {
                        let all = for_each.iter().flat_map(|r| self.ref_players(r, s));
                        all.map(|p| Some(Joins::For(p))).collect()
                    }
                    Some(InCombat::AttackingEach(whom)) => {
                        let all = self.ref_players(whom, s).into_iter();
                        all.map(|p| Some(Joins::AttackNear(p))).collect()
                    }
                    how => vec![self.joins(how.as_ref(), s)],
                };
                let new = |def: &TokenDef| {
                    let of = def.chosen_type.as_ref().and_then(|slot| self.chosen(slot, s));
                    let kind = match of {
                        Some(Chosen::Word(Word::Subtype(t))) => Some(t),
                        _ => None,
                    };
                    let subtypes =
                        kind.into_iter().copied().chain(def.subtypes.iter().copied()).collect();
                    let abilities = crate::words::made_by(&def.abilities, s.source);
                    let def = TokenDef { subtypes, abilities, ..def.clone() };
                    vec![Arc::new(def.chars(&|v| self.value(v, s, None)))]
                };
                let tokens = match token {
                    Token::New(def) => new(def),
                    Token::Named(t) => new(&t.def()),
                    Token::OfCard(name) => self.oracle(name).into_iter().collect(),
                    // Also of something that has left. [CR 608.2h, 707.2]
                    Token::CopyOf { of, except } => {
                        let of = self.refs(of, s).into_iter().filter_map(Entity::object);
                        // [CR 707.8a]
                        let copy = |o| {
                            self.made_as_copy(o, |c| {
                                self.changed_copy(c, o, except, s, (None, None))
                            })
                        };
                        of.map(|o| Arc::new(copy(o))).collect()
                    }
                };
                let to = attached.as_ref().map(|r| self.refs(r, s));
                let mut events = vec![];
                for by in self.in_turn_order(self.ref_players(who, s)) {
                    let count = self.value(count, s, Some(by.into())).max(0) as u32;
                    let with = counters.iter().map(|(k, n)| (k.clone(), self.count(n, s) as u32));
                    let with: Counters = with.filter(|(_, n)| *n > 0).collect();
                    if count == 0 {
                        continue;
                    }
                    let all = each.iter().flat_map(|j| tokens.iter().map(move |t| (*j, t)));
                    for (joins, token) in all {
                        let some = |attached| Event::CreateTokens {
                            token: token.clone(),
                            count,
                            by,
                            tapped: *tapped,
                            attached,
                            joins,
                            counters: with.clone(),
                        };
                        match &to {
                            Some(v) if !v.is_empty() => {
                                events.extend(v.iter().map(|h| some(Some(*h))));
                            }
                            // [CR 303.4i]
                            Some(_) if token.is_aura() => {}
                            _ => events.push(some(None)),
                        }
                    }
                }
                if events.is_empty() {
                    if let Some(slot) = slot {
                        f.scope.slots.insert(slot.clone(), vec![]);
                    }
                } else {
                    f.doing = Doing::Store(slot.clone());
                }
                self.go_on(f, events);
            }
            // [CR 500.8, 500.9, 500.10, 500.10a]
            Effect::Extra { what, after, count, who } => {
                let theirs = |r: &Ref| self.active_among(&self.ref_players(r, s)).is_some();
                let n = if who.as_ref().is_none_or(theirs) { self.count(count, s) } else { 0 };
                let steps = |e: &Extra| match e {
                    Extra::Combat => Step::COMBAT.to_vec(),
                    Extra::Main => vec![Step::PostcombatMain],
                    Extra::Step(step) => vec![*step],
                };
                let all = std::iter::repeat_n(what.iter().map(steps), n).flatten();
                let event = match after {
                    After::ThisPhase => Event::AddPhases { phases: all.collect() },
                    After::ThisStep => {
                        Event::AddSteps { steps: all.flatten().collect(), before: None }
                    }
                    After::Before(step) => {
                        Event::AddSteps { steps: all.flatten().collect(), before: Some(*step) }
                    }
                };
                self.go_on(f, vec![event]);
            }
            // One at a time, in turn order. Several players of a team take one together.
            // [CR 500.7, 805.8]
            Effect::ExtraTurn { who, count, skips } => {
                let n = self.count(count, s);
                let who = self.ref_players(who, s).into_iter().map(|p| self.primary(p));
                let mut who: Vec<_> = who.collect();
                who.dedup();
                let all = std::iter::repeat_n(who, n).flatten();
                let extra = |player| Event::ExtraTurn { player, skips: skips.clone() };
                self.go_on(f, all.map(extra).collect());
            }
            Effect::Join { what, combat } => {
                let all = self.ref_objects(what, s).into_iter();
                let joins = self.joins(Some(combat), s);
                let events = match joins {
                    Some(_) => all.map(|obj| Event::Join { obj, joins }).collect(),
                    None => vec![],
                };
                self.go_on(f, events);
            }
            // [CR 509.1h]
            Effect::BecomeBlocked(what) => {
                let all = self.ref_objects(what, s).into_iter();
                let free = |o: &ObjId| {
                    let mut all = self.turn.attackers.iter();
                    all.any(|a| a.obj == *o && a.blocked != Some(true))
                };
                // All of a band. [CR 702.22i]
                let mut all: Vec<_> = all.flat_map(|o| self.band(o)).filter(free).collect();
                all.sort();
                all.dedup();
                let events = all.into_iter().map(|obj| Event::BecomeBlocked { obj }).collect();
                self.go_on(f, events);
            }
            // [CR 506.4]
            // [CR 702.26e]
            Effect::Phase { out, back } => {
                let out = out.as_ref().map_or(vec![], |r| self.ref_objects(r, s));
                let is_back = |o: &&ObjId| {
                    let direct = self.obj(**o).phased.as_ref().is_some_and(|p| p.with.is_none());
                    let like = |what: &Vec<_>| self.has_qualities((**o).into(), what, s);
                    direct && back.as_ref().is_some_and(like)
                };
                let back: Vec<_> = self.phased_out.iter().filter(is_back).copied().collect();
                let events = [self.phasing_in(&back, false), self.phasing_out(&out, false)];
                self.go_on(f, events.concat());
            }
            // Not if that has left already. [CR 610.4b, 610.4c]
            Effect::PhaseOutUntilLeaves { what, host, tapped } => {
                let host = self.refs(host, s).into_iter().filter_map(Entity::object);
                let host = host.into_iter().find(|o| self.is_permanent(*o));
                let events = self.phasing_out(&self.ref_objects(what, s), true);
                if let Some(host) = host.filter(|_| !events.is_empty()) {
                    f.doing = Doing::PhasedUntil(host, *tapped);
                    return self.go_on(f, events);
                }
                self.frames.push(Frame::Run(f));
            }
            Effect::RemoveFromCombat(what) => {
                let all = self.ref_objects(what, s).into_iter();
                let events = all.map(|obj| Event::RemoveFromCombat { obj }).collect();
                self.go_on(f, events);
            }
            // [CR 508.7, 508.7a, 508.7b, 508.7c, 508.7d, 508.7e, 801.5a]
            Effect::Reselect { who, what } => {
                let p = self.ref_players(who, s).first().copied();
                let what = self.ref_objects(what, s).first().copied();
                let what = what.filter(|o| self.turn.attackers.iter().any(|a| a.obj == *o));
                let (Some(p), Some(obj)) = (p, what) else { return self.go_on(f, vec![]) };
                let from = self.attackable().into_iter().map(|x| x.0);
                let from: Vec<_> = from.filter(|e| self.reaches(p, s.source, *e)).collect();
                let target = match self.take_entities() {
                    Some(v) => v[0],
                    None if from.is_empty() => return self.go_on(f, vec![]),
                    None if from.len() == 1 => from[0],
                    None => {
                        self.frames.push(again(f, Doing::Nothing));
                        let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                        return self.ask_about(p, Reason::AttackWhat, kind, Some(obj));
                    }
                };
                self.go_on(f, vec![Event::Reselect { obj, target }]);
            }
            // [CR 114.2]
            Effect::Emblem { who, name, abilities } => {
                let emblem = Arc::new(Chars::emblem(name.clone(), abilities));
                let who = self.ref_players(who, s).into_iter();
                let event = |player| Event::CreateEmblem { emblem: emblem.clone(), player };
                let events = who.map(event).collect();
                self.go_on(f, events);
            }
            Effect::Remember { slot, value } => {
                let n = self.value(value, s, None);
                f.scope.numbers.insert(slot.clone(), n);
                self.frames.push(Frame::Run(f));
            }
            Effect::RememberCopy { of, slot } => {
                if let Some(of) = self.refs(of, s).into_iter().find_map(Entity::object) {
                    let copy = Chosen::Copy(Arc::new(self.copy_of(of, &[], s, (None, None))));
                    f.scope.words.insert(slot.clone(), copy);
                }
                self.frames.push(Frame::Run(f));
            }
            Effect::Change(does) => {
                self.change_event(does, s);
                self.frames.push(Frame::Run(f));
            }
            // [CR 607.2d, 607.2f]
            // [CR 201.4]
            Effect::ChooseWord { who, from: Words::CardNames(what), slot } => {
                let Some(p) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let mut all = self.card_names(p, what, s);
                if all.is_empty() {
                    return self.frames.push(Frame::Run(f));
                }
                let Some(i) = self.take_choice() else {
                    let names = all.into_iter().map(|(name, _)| name).collect();
                    let source = s.source;
                    self.frames.push(again(f, Doing::Nothing));
                    return self.ask_about(
                        p,
                        Reason::ChooseWord,
                        Kind::Name { names },
                        Some(source),
                    );
                };
                f.scope.words.insert(slot.clone(), Chosen::Named(all.swap_remove(i).1));
                self.frames.push(Frame::Run(f));
            }
            Effect::ChooseWord { who, from, slot } => {
                let words = match from {
                    // [CR 205.3e]
                    Words::Any(kind) => Word::all(*kind),
                    Words::These(v) => v.clone(),
                    _ => vec![],
                };
                let mut all: Vec<_> =
                    words.into_iter().map(|w| (Choice::Word(w), Chosen::Word(w))).collect();
                if *from == Words::AnySector {
                    all.extend(Sector::ALL.map(|x| (Choice::Sector(x), Chosen::Sector(x))));
                }
                if let Words::Named(v) | Words::Fresh(v) = from {
                    let fresh = matches!(from, Words::Fresh(_));
                    let named = v.iter().enumerate().filter(|(_, w)| {
                        !fresh || self.links(s).is_none_or(|l| !l.numbers.contains_key(*w))
                    });
                    all.extend(named.map(|(i, w)| (Choice::Mode(i), Chosen::Named(w.clone()))));
                }
                let p = self.ref_players(who, s).first().copied().filter(|_| !all.is_empty());
                let Some(p) = p else {
                    return self.frames.push(Frame::Run(f));
                };
                let Some(i) = self.take_choice() else {
                    let options = all.iter().map(|(c, _)| *c).collect();
                    let source = s.source;
                    self.frames.push(again(f, Doing::Nothing));
                    let kind = Kind::Choose { options, reverses: None };
                    return self.ask_about(p, Reason::ChooseWord, kind, Some(source));
                };
                let word = all.swap_remove(i).1;
                let (obj, given, fresh) = (s.source, s.given, matches!(from, Words::Fresh(_)));
                f.scope.words.insert(slot.clone(), word.clone());
                if let (true, Chosen::Named(name)) = (fresh, word) {
                    // Under its own name, so that it isn't chosen again.
                    let number = Some(1);
                    let e =
                        Event::Link { obj, given, slot: name, what: vec![], number, word: None };
                    return self.go_on(f, vec![e]);
                }
                self.frames.push(Frame::Run(f));
            }
            // [CR 107.1b, 107.1c]
            Effect::ChooseNumber { who, min, max, slot } => {
                let max = self.count(max, s) as u32;
                let min = (*min).min(max);
                let who = self.ref_players(who, s).first().copied();
                let n = match (self.take_number(), who) {
                    (Some(n), _) => n,
                    (None, Some(p)) => {
                        self.frames.push(again(f, Doing::Nothing));
                        return self.ask(p, Reason::Amount, Kind::Number { min, max });
                    }
                    (None, None) => 0,
                };
                f.scope.numbers.insert(slot.clone(), n as i32);
                self.frames.push(Frame::Run(f));
            }
            // [CR 707.10, 707.10b, 707.10c]
            Effect::Copy { who, what, count, new_targets, each, at, except } => {
                let Some(you) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let (mut left, mut done) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Retarget { left, done } => (left, done),
                    _ => {
                        let copy = |e: Entity| {
                            let o = self.obj(e.object()?);
                            let mut announced =
                                self.with_current_text(o.id, o.announced.as_deref()?);
                            let kind = match &o.kind {
                                ObjKind::Ability(a) => ObjKind::Ability(a.clone()),
                                _ => {
                                    let copy = self.copy_of(o.id, except, &f.scope, (None, None));
                                    if !except.is_empty() {
                                        // Without what it doesn't say any more. [CR 702.50a]
                                        let says = |c: &Chars, p: &Part| {
                                            let all = c.spells();
                                            let modes = all.iter().filter_map(|b| b.modes.as_ref());
                                            let mut modes = modes.flat_map(|m| &m.options);
                                            all.contains(&p.body) || modes.any(|m| *m == p.body)
                                        };
                                        let whole = self.copy_of(o.id, &[], &f.scope, (None, None));
                                        announced
                                            .parts
                                            .retain(|p| says(&copy, p) || !says(&whole, p));
                                    }
                                    // [CR 707.10g]
                                    let faces = self.made_as_copy(o.id, |c| {
                                        self.changed_copy(c, o.id, except, &f.scope, (None, None))
                                    });
                                    ObjKind::Copy(Arc::new(Chars { other: faces.other, ..copy }))
                                }
                            };
                            let scope = Scope { you, ..self.stack_scope(o.id, &announced) };
                            let change = Change::New;
                            Some((Some(kind), Retarget::new(o.id, None, scope, change, announced)))
                        };
                        let all = self.refs(what, &f.scope).into_iter();
                        if let Some(each) = each.as_ref().or(at.as_ref()) {
                            let copies: Vec<_> = all.filter_map(copy).collect();
                            let of = self.refs(each, &f.scope);
                            let able = |e: &Entity| copies.iter().any(|(_, r)| self.aimed(r, *e));
                            let mut of: Vec<_> = of.into_iter().filter(able).collect();
                            if of.len() > 1 {
                                let Some(v) = self.take_entities() else {
                                    // [CR 707.10d, 707.10e]
                                    let (n, ordered, why) = match at {
                                        Some(_) => (1, false, Reason::ChooseObjects),
                                        None => (of.len(), true, Reason::CopyOrder),
                                    };
                                    let kind = Kind::Select { from: of, min: n, max: n, ordered };
                                    self.frames.push(again(f, Doing::Nothing));
                                    return self.ask(you, why, kind);
                                };
                                of = v;
                            }
                            let mut left = vec![];
                            for e in of {
                                for (kind, r) in copies.iter().filter(|(_, r)| self.aimed(r, e)) {
                                    let mut r = r.clone();
                                    let lists =
                                        r.announced.parts.iter_mut().flat_map(|p| &mut p.targets);
                                    lists.filter(|v| !v.is_empty()).for_each(|v| *v = vec![e]);
                                    left.push((kind.clone(), r));
                                }
                            }
                            return self.put_copies(f, left);
                        }
                        let n = self.count(count, &f.scope);
                        (all.flat_map(|e| vec![e; n]).filter_map(copy).collect(), vec![])
                    }
                };
                while let Some((_, r)) = left.first_mut() {
                    if *new_targets && !self.choose_targets(you, r) {
                        self.frames.push(again(f, Doing::Retarget { left, done }));
                        return;
                    }
                    let (kind, mut r) = left.remove(0);
                    r.announced.spent.clear(); // Mana isn't an object. [CR 707.10]
                    self.settle_for_whom(&mut r.announced);
                    done.push(Event::PutOnStack {
                        kind: kind.expect("set above"),
                        controller: you,
                        side: self.copied_side(r.obj),
                        announced: Arc::new(r.announced),
                        became: None,
                    });
                }
                self.go_on(f, done);
            }
            // [CR 115.7]
            Effect::ChangeTargets { what, how, to } => {
                let (mut left, mut done) = match std::mem::replace(&mut f.doing, Doing::Nothing) {
                    Doing::Retarget { left, done } => (left, done),
                    _ => {
                        let v = self.ref_objects(what, &f.scope).into_iter();
                        let begin = |id| {
                            let announced =
                                self.with_current_text(id, self.obj(id).announced.as_deref()?);
                            let scope = self.stack_scope(id, &announced);
                            let mut r = Retarget::new(id, Some(id), scope, *how, announced);
                            r.to = to.as_ref().map(|to| self.refs(to, &f.scope));
                            Some((None, r))
                        };
                        (v.filter_map(begin).collect::<Vec<_>>(), vec![])
                    }
                };
                while let Some((_, r)) = left.first_mut() {
                    if !self.choose_targets(you, r) {
                        self.frames.push(again(f, Doing::Retarget { left, done }));
                        return;
                    }
                    let (_, r) = left.remove(0);
                    let before = r.old.iter().flatten().flatten().copied().collect::<Vec<_>>();
                    let now = r.announced.parts.iter().flat_map(|p| p.targets.iter().flatten());
                    let targets = now.filter(|t| !before.contains(t)).copied().collect();
                    let mut announced = r.announced;
                    self.settle_for_whom(&mut announced);
                    let announced = Arc::new(announced);
                    done.push(Event::Announce { obj: r.obj, announced, targets });
                }
                self.go_on(f, done);
            }
            // "Instead" about a part of its own effect as well: before any event is proposed.
            // [CR 614.15, 616.1a]
            Effect::If { cond, then, or_else } => {
                let branch = if self.holds(cond, s) { then } else { or_else };
                f.blocks.push(Block::new(branch.clone()));
                self.frames.push(Frame::Run(f));
            }
            Effect::Process { does, again } => {
                let next = [effect.clone()].into();
                let then = Effect::If { cond: again.clone(), then: next, or_else: [].into() };
                f.blocks.push(Block::new([then].into()));
                f.blocks.push(Block::new(does.clone()));
                self.frames.push(Frame::Run(f));
            }
            // [CR 603.5, 608.2d]
            Effect::May { who, then, or_else } => {
                let once = self.once_each_turn(&f);
                let done = once.is_some_and(|(o, i)| self.has_done(o, i, f.scope.you));
                let able = !done && self.may_choose(then, &f.scope);
                let Some(p) = self.ref_players(who, &f.scope).first().copied().filter(|_| able)
                else {
                    // They can't, so they don't. [CR 118.12]
                    f.blocks.push(Block::new(or_else.clone()));
                    return self.frames.push(Frame::Run(f));
                };
                match self.take_yes() {
                    None => {
                        self.frames.push(again(f, Doing::Nothing));
                        self.ask(p, Reason::May, Kind::YesNo);
                    }
                    Some(yes) => {
                        f.blocks.push(Block::new(if yes { then } else { or_else }.clone()));
                        let used = once.filter(|_| yes);
                        let (once, done) = (false, Some(f.scope.you));
                        let used =
                            used.map(|(obj, ability)| Event::Used { obj, ability, once, done });
                        self.go_on(f, used.into_iter().collect());
                    }
                }
            }
            // [CR 118.12, 608.2g]
            // "Unless" is written with `or_else`. [CR 118.12, 118.12a]
            Effect::MayPay { must, who, cost, choose_x, any_number, max_x, then, or_else } => {
                let p = self.ref_players(who, s).first().copied();
                let concrete = self.concrete(cost, s);
                let cost = concrete.as_deref().unwrap_or_default();
                let s = &Scope { x: if *choose_x { 0 } else { s.x }, ..s.clone() };
                let p = p.filter(|_| concrete.is_some());
                let able = p.filter(|p| self.could_pay(*p, cost, s));
                // [CR 603.12a]
                let mut all = vec![];
                if let Some(p) = able.filter(|_| *any_number) {
                    let times = |n: u32| vec![cost.to_vec(); n as usize].concat();
                    let Some(n) = self.take_number() else {
                        let most = max_x.as_ref().map_or(u32::MAX, |m| self.count(m, s) as u32);
                        let more = |n: &u32| *n < most && self.could_pay(p, &times(n + 1), s);
                        let max = (1..).find(|n| !more(n)).expect("nobody can pay forever");
                        self.frames.push(again(f, Doing::ChoosingX));
                        return self.ask(p, Reason::HowOften, Kind::Number { min: 0, max });
                    };
                    all = times(n);
                    f.scope.x = n as i32;
                }
                let able = able.filter(|_| !*any_number || !all.is_empty());
                let cost = if *any_number { &all[..] } else { cost };
                let chosen = matches!(f.doing, Doing::ChoosingX);
                let yes = match able {
                    None => false,
                    Some(_) if chosen || *must || *any_number => true,
                    Some(p) => match self.take_yes() {
                        Some(yes) => yes,
                        None => {
                            self.quiet.unless = then.is_empty() && !or_else.is_empty();
                            self.frames.push(again(f, Doing::Nothing));
                            return self.ask(p, Reason::MayPay, Kind::YesNo);
                        }
                    },
                };
                if let Some(p) = able.filter(|_| yes && *choose_x) {
                    let Some(x) = self.take_number() else {
                        let limit = self.x_limit(p, cost, s);
                        let most = max_x.as_ref().map(|m| self.count(m, s) as u32);
                        let max = most.map_or(limit, |m| m.min(limit));
                        self.frames.push(again(f, Doing::ChoosingX));
                        return self.ask(p, Reason::X, Kind::Number { min: 0, max });
                    };
                    f.scope.x = x as i32;
                }
                let scope = f.scope.clone();
                let paying =
                    |before| Doing::Paying { then: then.clone(), or_else: or_else.clone(), before };
                self.paid = None;
                f.doing = paying(None);
                self.frames.push(Frame::Run(f.clone()));
                if let Some(p) = able.filter(|_| yes) {
                    let before = self.snapshot();
                    f.doing = paying(Some(before));
                    *self.frames.last_mut().expect("just pushed") = Frame::Run(f);
                    self.pay(p, cost, scope);
                }
            }
            // [CR 608.2d]
            Effect::Choose { who, from, min, max, ordered, random, slot } => {
                let mut from = self.choosable(who, from, s);
                let p = self.choosers(who, s).first().copied();
                let max = self.count(max, s).min(from.len());
                let min = self.count(min, s).min(max);
                let p = p.filter(|_| max > 0);
                let chosen = match (p, self.take_entities()) {
                    (_, Some(v)) => v,
                    (None, None) => vec![],
                    (Some(_), None) if *random => {
                        self.rng.shuffle(&mut from);
                        from.truncate(max);
                        from
                    }
                    (Some(p), None) => {
                        self.frames.push(again(f, Doing::Nothing));
                        let kind = Kind::Select { from, min, max, ordered: *ordered };
                        return self.ask(p, Reason::ChooseObjects, kind);
                    }
                };
                f.scope.slots.insert(slot.clone(), chosen);
                self.frames.push(Frame::Run(f));
            }
            // [CR 610.3a, 610.3b]
            // [CR 610.3, 610.3a]
            Effect::ExileUntilLeaves { what, host } => {
                let on_field =
                    |o: &ObjId| self.present(*o).is_some_and(|o| o.zone == Zone::Battlefield);
                let host = self.ref_objects(host, s).into_iter().find(on_field);
                let moves = |o| {
                    let to = Move::new(o, Zone::Exile, MoveCause::Effect);
                    Event::Move(Move { by: Some(you), ..to })
                };
                let events: Vec<_> = self.ref_objects(what, s).into_iter().map(moves).collect();
                if let Some(host) = host.filter(|_| !events.is_empty()) {
                    f.doing = Doing::ExiledUntil(host);
                    return self.go_on(f, events);
                }
                self.frames.push(Frame::Run(f));
            }
            Effect::Arrange(what) => {
                let cards = self.ref_objects(what, s);
                let event = cards.first().map(|c| Event::Arrange {
                    player: self.obj(*c).owner,
                    by: you,
                    cards: cards.clone(),
                });
                self.go_on(f, event.into_iter().collect());
            }
            // [CR 603.7a, 603.7c, 603.7d, 603.7e, 603.7f, 107.3n]
            Effect::Delayed { ability, this_turn, next, always } => {
                let d = Delayed {
                    created: self.clock,
                    given: s.given,
                    source: s.source,
                    controller: you,
                    ability: ability.clone(),
                    slots: s.slots.clone(),
                    x: Some(s.x),
                    this_turn: *this_turn,
                    marker: self.marker(),
                    always: *always,
                    next: *next,
                };
                self.go_on(f, vec![Event::CreateDelayed(Box::new(d))]);
            }
            // [CR 607.1, 607.1c, 607.2b, 614.14]
            Effect::Link(slot) => {
                let what = s.slots.get(slot).cloned().unwrap_or_default();
                let (number, word) = (s.numbers.get(slot).copied(), s.words.get(slot).cloned());
                let (obj, given, slot) = (s.source, s.given, slot.clone());
                let e = Event::Link { obj, given, slot, what, number, word };
                self.go_on(f, vec![e]);
            }
            // [CR 104.2b, 104.3e]
            // [CR 104.4c]
            // [CR 104.4c, 801.15]
            Effect::DrawGame => self.go_on(f, self.drawn_for(&[you])),
            Effect::WinGame(who) => {
                let who = self.ref_players(who, s).into_iter();
                let events = who.flat_map(|player| self.wins(player)).collect();
                self.go_on(f, events);
            }
            Effect::LoseGame(who) => {
                let who = self.ref_players(who, s).into_iter();
                let reason = LossReason::Effect;
                let events = who.map(|player| Event::LoseGame { player, reason }).collect();
                self.go_on(f, events);
            }
            // [CR 608.2g, 118.9, 702.35b]
            Effect::CastFree { who, .. }
            | Effect::CastFor { who, .. }
            | Effect::CastPaying { who, .. } => {
                let Some(p) = self.ref_players(who, s).first().copied() else {
                    return self.frames.push(Frame::Run(f));
                };
                let nothing = (&[][..], s);
                let (what, permit, how) = match effect {
                    Effect::CastFree { what, play, only, transformed, .. } => {
                        let (play, transformed) = (*play, *transformed);
                        (what, None, Offer { permit: None, play, transformed, only: (only, s) })
                    }
                    Effect::CastFor { what, cost, name, play, .. } => {
                        let name = name.as_ref().map(|n| paid_as(n, s.given));
                        let permit = Permit::only(cost.clone(), name);
                        let how =
                            Offer { permit: None, play: *play, transformed: false, only: nothing };
                        (what, Some(permit), how)
                    }
                    Effect::CastPaying { what, play, .. } => {
                        let how =
                            Offer { permit: None, play: *play, transformed: false, only: nothing };
                        (what, Some(Permit::USUAL), how)
                    }
                    _ => unreachable!(),
                };
                let how = Offer { permit: permit.as_ref(), ..how };
                let ways = |g: &Game, c: ObjId| g.ways_to_cast(p, c, &how);
                let (must, any_number) = match effect {
                    Effect::CastFree { must, any_number, .. } => (*must, *any_number),
                    _ => (false, false),
                };
                let (first, spend_all) = match effect {
                    Effect::CastPaying { must, spend_all, .. } => {
                        (*must && !matches!(f.doing, Doing::Tried), *spend_all)
                    }
                    _ => (false, false),
                };
                let casting =
                    if let Doing::CastingAs(card) = &f.doing { Some(*card) } else { None };
                let chosen = match casting {
                    // As what they cast it. [CR 709.3, 712.8b]
                    Some(card) => {
                        let ways = ways(self, card);
                        match self.take_choice() {
                            Some(i) => ways[i],
                            None => {
                                self.frames.push(again(f, Doing::CastingAs(card)));
                                let kind = Kind::Choose { options: ways, reverses: None };
                                return self.ask(p, Reason::CastAs, kind);
                            }
                        }
                    }
                    _ => {
                        let mut cards = self.ref_objects(what, s);
                        cards.retain(|c| !ways(self, *c).is_empty());
                        if cards.is_empty() {
                            return self.frames.push(Frame::Run(f));
                        }
                        let Some(chosen) = self.take_objects() else {
                            let must =
                                first || must && cards.iter().all(|c| self.must_cast_free(p, *c));
                            let doing = f.doing.clone();
                            self.frames.push(again(f, doing));
                            return self.ask_to_cast(p, cards, must);
                        };
                        let Some(card) = chosen.first() else {
                            return self.frames.push(Frame::Run(f));
                        };
                        let ways = ways(self, *card);
                        if ways.len() > 1 {
                            return self.frames.push(again(f, Doing::CastingAs(*card)));
                        }
                        ways[0]
                    }
                };
                // If it proves illegal, they may choose again. [CR 734.1]
                let tried = matches!(effect, Effect::CastPaying { must: true, .. });
                let doing = if tried { Doing::Tried } else { Doing::Nothing };
                self.frames.push(again(f.clone(), doing));
                let before = self.snapshot();
                if !any_number {
                    self.frames.pop();
                    self.frames.push(Frame::Run(Box::new(Run { doing: Doing::Nothing, ..*f })));
                }
                self.cast_or_play(p, chosen, permit, before);
                if let (true, Some(Frame::Announce(f))) = (spend_all, self.frames.last_mut()) {
                    f.spend_all();
                }
            }
            // It has triggered already, so it only has to be put on the stack.
            // [CR 603.12]
            Effect::Reflexive { body, x } => {
                let x = x.as_ref().map_or(s.x, |x| self.value(x, s, None));
                let ability = StackAbility::new(s.source, body.clone(), None, None);
                let now = Pending {
                    id: self.new_id(),
                    slots: s.slots.clone(),
                    x: Some(x),
                    ..Pending::new(you, ability, s.cause.clone())
                };
                self.triggered.push(now);
                self.frames.push(Frame::Run(f));
            }
        }
    }

    /// The two piles while a player chooses one of them. [CR 700.3]
    pub(crate) fn piles(&self) -> &[Vec<Entity>] {
        match self.frames.last() {
            Some(Frame::Run(run)) => match &run.doing {
                Doing::Piles(piles) => piles,
                _ => &[],
            },
            _ => &[],
        }
    }
    /// For what is resolving. [CR 101.4b]
    pub(crate) fn chosen_so_far(&self) -> &[ObjId] {
        let run = self.frames.iter().rev().find_map(|f| match f {
            Frame::Run(run) => Some(run),
            _ => None,
        });
        match run.map(|r| &r.doing) {
            Some(Doing::Choosing { chosen, .. }) => chosen,
            Some(Doing::Searching(now)) => &now.found,
            _ => &[],
        }
    }

    fn running_ability(&self, f: &Run) -> Option<Ability> {
        match &self.obj(f.obj?).kind {
            ObjKind::Ability(a) => a.whole.clone(),
            _ => None,
        }
    }

    /// The source and position of an ability that says "do this only once each turn".
    /// Once done, others of it on the stack do nothing. [CR 603.2h]
    fn once_each_turn(&self, f: &Run) -> Option<(ObjId, AbilityId)> {
        match &self.obj(f.obj?).kind {
            ObjKind::Ability(a) if a.do_once => a.index.map(|i| (a.source, i)),
            _ => None,
        }
    }

    fn look_through(&self, effect: &Effect, who: &[PlayerId], s: &Scope) -> Vec<Event> {
        let Effect::Search { of, zones, .. } = effect else { return vec![] };
        let of = of.as_ref().map(|r| self.ref_players(r, s).first().copied());
        let one = |player: &PlayerId| {
            let whose = of.unwrap_or(Some(*player))?;
            let zones = self.searchable(*player, zones);
            Some(Event::Search { player: *player, whose, zones, top: None })
        };
        who.iter().filter_map(one).collect()
    }

    /// While they look, before finding anything, players may cast some cards from
    /// their libraries, as often as they like. `run` goes on with this instruction.
    // [CR 608.2g]
    fn look(&mut self, p: PlayerId, whose: PlayerId, effect: &Effect, now: Search, run: Frame) {
        let Frame::Run(mut run) = run else { unreachable!() };
        let how = Offer {
            permit: Some(&Permit::USUAL),
            play: false,
            transformed: false,
            only: (&[], &run.scope.clone()),
        };
        // As what they cast it. [CR 702.37c, 709.3]
        if let Some(card) = now.casting {
            let ways = self.ways_to_cast(p, card, &how);
            let way = match self.take_choice() {
                _ if ways.len() == 1 => ways[0],
                Some(i) => ways[i],
                None => {
                    run.doing = Doing::Searching(now);
                    self.frames.push(Frame::Run(run));
                    let kind = Kind::Choose { options: ways, reverses: None };
                    return self.ask(p, Reason::CastAs, kind);
                }
            };
            run.doing = Doing::Searching(Search { casting: None, ..now });
            self.frames.push(Frame::Run(run));
            let before = self.snapshot();
            return self.cast_or_play(p, way, Some(Permit::USUAL), before);
        }
        let mut cards = vec![];
        if matches!(effect, Effect::Search { zones, .. }
            if self.searchable(p, zones).contains(&Zone::Library))
            && p == whose
        {
            let able = |c: &ObjId| self.chars(*c).abilities.contains(&Ability::CastWhileSearching);
            cards.extend(self.player(p).library.iter().copied().filter(able));
            cards.retain(|c| !self.ways_to_cast(p, *c, &how).is_empty());
        }
        let find = Search { stage: SearchStage::Find, ..now.clone() };
        if cards.is_empty() {
            run.doing = Doing::Searching(find);
            return self.frames.push(Frame::Run(run));
        }
        match self.take_objects() {
            None => {
                run.doing = Doing::Searching(now);
                self.frames.push(Frame::Run(run));
                self.ask_to_cast(p, cards, false);
            }
            Some(chosen) if chosen.is_empty() => {
                run.doing = Doing::Searching(find);
                self.frames.push(Frame::Run(run));
            }
            Some(chosen) => {
                run.doing = Doing::Searching(Search { casting: Some(chosen[0]), ..now });
                self.frames.push(Frame::Run(run));
            }
        }
    }

    /// What `p` finds, once they have chosen. [CR 701.23b, 701.23c, 701.23d]
    fn find_cards(
        &mut self,
        p: PlayerId,
        whose: PlayerId,
        effect: &Effect,
        s: &Scope,
    ) -> Result<Vec<ObjId>, Box<Kind>> {
        let Effect::Search { zones, what, max, .. } = effect else { return Ok(vec![]) };
        let zones = self.searchable(p, zones);
        let top = s.numbers.get(&top_of(p)).map(|n| *n as u32);
        let all = zones.iter().flat_map(|z| self.seen_in(*z, whose, top));
        let fits = |o: &ObjId| {
            let o = self.obj(*o);
            o.owner == whose && self.has_qualities(o.id.into(), what, s)
        };
        let (hidden, open): (Vec<_>, Vec<_>) =
            all.filter(fits).partition(|o| self.obj(*o).zone.is_hidden());
        let max = self.count(max, s);
        // What everybody can see has to be found, and any card if any will do.
        let (sure, from) = if open.len() + hidden.len() > max {
            (vec![], [open, hidden].concat())
        } else {
            (open, hidden)
        };
        let max = (max - sure.len()).min(from.len());
        let in_the_open = from.iter().filter(|o| !self.obj(**o).zone.is_hidden()).count();
        let min = if what.is_empty() { max } else { in_the_open.min(max) };
        if max == 0 {
            return Ok(sure);
        }
        match self.take_objects() {
            Some(more) => Ok([sure, more].concat()),
            None => {
                let from = from.into_iter().map(Entity::Object).collect();
                Err(Box::new(Kind::Select { from, min, max, ordered: false }))
            }
        }
    }
    /// Whether this player is searching their library now, whatever else happens meanwhile.
    pub(crate) fn is_searching(&self, p: PlayerId) -> bool {
        self.frames.iter().any(|f| match f {
            Frame::Run(run) => match &run.doing {
                Doing::Searching(now) => match now.stage {
                    SearchStage::Who => false,
                    SearchStage::Look | SearchStage::Find => {
                        now.left.first() == Some(&p) && now.own.contains(&p)
                    }
                    SearchStage::Found => now.own.contains(&p),
                },
                _ => false,
            },
            _ => false,
        })
    }

    fn searched(&mut self, mut f: Box<Run>, effect: &Effect, now: Search) {
        let Effect::Search { reveal, slot, optional, .. } = effect else { return };
        let store = now.found.iter().map(|o| Entity::Object(*o)).collect();
        f.scope.slots.insert(slot.clone(), store);
        if let Some(name) = optional {
            let who = now.who.into_iter().map(Entity::Player).collect();
            f.scope.slots.insert(name.clone(), who);
        }
        let mut events = vec![];
        // [CR 701.23e]
        if *reveal && !now.found.is_empty() {
            f.scope.shown.extend(&now.found);
            events.push(Event::Reveal { cards: now.found, to: PlayerSet::ALL });
        }
        self.go_on(f, events);
    }

    /// Offer to cast one of these, or none. [CR 608.2g]
    fn ask_to_cast(&mut self, p: PlayerId, cards: Vec<ObjId>, must: bool) {
        let from = cards.into_iter().map(Entity::Object).collect();
        let min = usize::from(must);
        self.ask(p, Reason::CastNow, Kind::Select { from, min, max: 1, ordered: false });
    }

    /// Put the top cards into the graveyard, as many as there are. [CR 701.17a, 701.17b]
    /// The cards in a zone, or those from the top of a library that a search is limited to.
    pub(crate) fn seen_in(&self, z: Zone, of: PlayerId, top: Option<u32>) -> Vec<ObjId> {
        let all = self.zone(z, of);
        let n = top.filter(|_| z == Zone::Library).map_or(all.len(), |n| n as usize);
        all[all.len().saturating_sub(n)..].to_vec()
    }

    pub(crate) fn mill(&self, p: PlayerId, count: usize) -> Vec<Event> {
        let top = self.player(p).library.iter().rev().filter(|o| !self.is_moving(**o)).take(count);
        top.map(|o| simple_move(*o, Zone::Graveyard, MoveCause::Mill)).collect()
    }

    /// Gaining or losing what it takes. [CR 119.5]
    /// Nobody gets a life total for which they would have to gain or lose life that they can't.
    /// [CR 119.7, 119.8]
    fn can_get_life_of(&self, player: PlayerId, of: PlayerId) -> bool {
        let e = self.life_becomes(player, self.player(of).life);
        e.is_none_or(|e| !self.cant_happen(&e))
    }
    /// These players, but only one of each team that shares its life total and poison counters:
    /// whom `by` chooses, or else the team. If that has to be asked first: those chosen before,
    /// whom to ask, and what. [CR 701.34b, 810.9d, 810.9f]
    fn one_per_team(
        &mut self,
        who: Vec<PlayerId>,
        by: Option<PlayerId>,
        doing: Doing,
    ) -> Result<Vec<PlayerId>, (Vec<PlayerId>, PlayerId, Vec<Choice>)> {
        let mut chosen = if let Doing::OnePerTeam(v) = doing { v } else { vec![] };
        let teams = self.pools(&who);
        while let Some(team) = teams.get(chosen.len()) {
            let i = if team.len() == 1 { Some(0) } else { self.take_choice() };
            let Some(i) = i else {
                let options = team.iter().map(|p| Choice::Player(*p)).collect();
                let asked = by.unwrap_or_else(|| self.primary(team[0]));
                return Err((chosen, asked, options));
            };
            chosen.push(team[i]);
        }
        Ok(chosen)
    }
    /// Whether each of these players can get one of these life totals.
    fn can_share_out(&self, players: &[PlayerId], left: &[PlayerId]) -> bool {
        let Some((first, others)) = players.split_first() else { return true };
        left.iter().filter(|of| self.can_get_life_of(*first, **of)).any(|of| {
            let rest: Vec<_> = left.iter().filter(|q| *q != of).copied().collect();
            self.can_share_out(others, &rest)
        })
    }
    fn life_becomes(&self, player: PlayerId, to: i32) -> Option<Event> {
        let now = self.player(player).life;
        let amount = now.abs_diff(to);
        match to.cmp(&now) {
            Ordering::Greater => Some(Event::GainLife { player, amount, lifelink: None }),
            Ordering::Less => Some(Event::LoseLife {
                player,
                amount,
                damage: false,
                paid: false,
                radiation: false,
            }),
            Ordering::Equal => None,
        }
    }

    /// How something enters combat. If it is to attack or block something that isn't
    /// there, it doesn't. [CR 508.4a, 509.4a]
    pub(crate) fn joins(&self, how: Option<&InCombat>, s: &Scope) -> Option<Joins> {
        let given = |r: &Option<Ref>| match r {
            Some(r) => self.refs(r, s).first().copied().map(Some),
            None => Some(None),
        };
        Some(match how? {
            InCombat::Attacking { whom } => Joins::Attack(given(whom)?),
            InCombat::AttackingEach(whom) => {
                Joins::AttackNear(self.ref_players(whom, s).first().copied()?)
            }
            InCombat::Blocking { what } => {
                let attacker = given(what)?.and_then(|e| e.object());
                Joins::Block { attacker, unblocked: false, fresh: false }
            }
        })
    }

    /// Players do, and objects as long as they are where they were, be it exile.
    /// [CR 122.1]
    pub(crate) fn can_have_counters(&self, e: Entity) -> bool {
        e.object().is_none_or(|o| self.present(o).is_some())
    }

    /// The counters an instruction talks about, of one player or object.
    fn taken(
        &self,
        from: Entity,
        kind: &Option<CounterKind>,
        count: &Option<Value>,
        s: &Scope,
    ) -> impl Iterator<Item = (CounterKind, u32)> + use<> {
        let limit = count.as_ref().map_or(u32::MAX, |v| self.count(v, s) as u32);
        let all = self.counters(from).iter();
        let these = all.filter(|(k, _)| kind.as_ref().is_none_or(|kind| kind == *k));
        let these = these.map(|(k, n)| (k.clone(), limit.min(*n))).filter(|x| x.1 > 0);
        these.collect::<Vec<_>>().into_iter()
    }

    /// Add some mana, unless it is none, and go on.
    fn add_mana(&mut self, mut f: Box<Run>, mut events: Vec<Event>) {
        events.retain(|e| !matches!(e, Event::AddMana { mana, .. } if mana.is_empty()));
        if !events.is_empty() {
            for e in events.iter_mut().filter(|_| f.tapped) {
                if let Event::AddMana { tapped, .. } = e {
                    *tapped = Some(f.scope.source);
                }
            }
            f.doing = Doing::CountMana;
        }
        self.go_on(f, events);
    }

    /// Continue with the next instruction after these events.
    /// The new objects of the batch just committed.
    fn just_made(&self) -> Vec<Entity> {
        let new = self.committed.iter().flat_map(|e| match e {
            Event::Move(m) => m.all_new().map(Entity::Object).collect(),
            Event::CopyCard { became, .. }
            | Event::CopyNamedCard { became, .. }
            | Event::CreateToken { became, .. } => became.map(Entity::Object).into_iter().collect(),
            _ => vec![],
        });
        new.collect()
    }

    fn go_on(&mut self, f: Box<Run>, events: Vec<Event>) {
        self.frames.push(Frame::Run(f));
        if !events.is_empty() {
            self.propose(events);
        }
    }

    fn in_turn_order(&self, players: Vec<PlayerId>) -> Vec<PlayerId> {
        self.apnap().filter(|p| players.contains(p)).collect()
    }
}

/// Where it is kept how many cards a player's search is limited to.
fn top_of(p: PlayerId) -> Slot {
    format!("#top {}", p.0).into()
}

pub(crate) fn put_counters(
    on: Entity,
    kind: &CounterKind,
    count: u32,
    by: PlayerId,
) -> Option<Event> {
    (count > 0).then(|| Event::PutCounters {
        on,
        kind: kind.clone(),
        count,
        by,
        effect: true,
        had: 0,
    })
}

/// Whether each of these old targets could be changed to another one of those that are left.
fn all_others(left: &[Entity], old: &[Entity]) -> bool {
    let Some((first, old)) = old.split_first() else { return true };
    left.iter().filter(|c| *c != first).any(|c| {
        let rest: Vec<_> = left.iter().filter(|x| *x != c).copied().collect();
        all_others(&rest, old)
    })
}

/// Changing the targets of one spell or ability, a "target" at a time.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
struct Retarget {
    obj: ObjId,
    /// The spell or ability itself can't be its own target. [CR 115.5]
    not: Option<ObjId>,
    scope: Scope,
    how: Change,
    /// What the new targets are limited to.
    to: Option<Vec<Entity>>,
    /// Which one is being changed, if only one is. [CR 115.7b]
    only: Option<(usize, usize, usize)>,
    /// With the new targets so far.
    announced: Announced,
    old: Vec<Vec<Vec<Entity>>>,
    at: (usize, usize),
    /// How many of several targets among which something is divided have been changed.
    nth: usize,
}

impl Retarget {
    fn new(
        obj: ObjId,
        not: Option<ObjId>,
        scope: Scope,
        how: Change,
        announced: Announced,
    ) -> Self {
        let old = announced.parts.iter().map(|p| p.targets.clone()).collect();
        Retarget { obj, not, scope, how, to: None, only: None, announced, old, at: (0, 0), nth: 0 }
    }

    fn scope_with(&self, targets: Vec<Vec<Entity>>) -> Scope {
        Scope { targets, ..self.scope.clone() }
    }
    fn change_nothing(&mut self) {
        for (part, old) in self.announced.parts.iter_mut().zip(&self.old) {
            part.targets.clone_from(old);
        }
    }
}

impl Game {
    /// What this player can choose from.
    pub(crate) fn choosable(
        &self,
        who: &Ref,
        from: &[crate::card::Filter],
        s: &Scope,
    ) -> Vec<Entity> {
        let mut from = self.find(from, s);
        from.retain(|e| e.object().is_none_or(|o| !self.is_moving(o)));
        let p = self.choosers(who, s).first().copied();
        // They have to be able to reach it as well. [CR 801.5a]
        from.retain(|e| p.is_none_or(|p| self.reaches(p, s.source, *e)));
        from
    }

    /// Continue choosing. False if a question has been asked.
    // The modes stay as they were chosen. [CR 115.8]
    // [CR 115.7a, 115.7d, 115.7e, 115.7f]
    fn choose_targets(&mut self, who: PlayerId, r: &mut Retarget) -> bool {
        if r.how == Change::One {
            return self.change_one_target(who, r);
        }
        loop {
            let (p, t) = r.at;
            let Some(part) = r.announced.parts.get(p) else { return true };
            let Some(old) = part.targets.get(t).cloned() else {
                r.at = (p + 1, 0);
                continue;
            };
            let new = part.targets[..t].to_vec();
            // Each share needs another target, and so does each player. [CR 115.7a, 115.7f]
            let for_each = part.body.targets[t].each.is_some();
            let shares = r.how == Change::All && old.len() > 1 && !part.divided[t].is_empty();
            if for_each || shares {
                if let Some(v) = self.take_entities() {
                    r.announced.parts[p].targets[t][r.nth] = v[0];
                    r.nth += 1;
                }
                let (all, was) = (self.candidates(r, p, &new), &r.old[p][t]);
                if r.nth < was.len() {
                    let now = &r.announced.parts[p].targets[t][..r.nth];
                    let left: Vec<_> = all.into_iter().filter(|c| !now.contains(c)).collect();
                    let fits = |c: &Entity, nth: usize| match r.how {
                        Change::New if *c == was[nth] => true,
                        Change::All if *c == was[nth] => false,
                        _ => self.is_for_them(&r.announced, (p, t, nth), *c),
                    };
                    let works = |c: &Entity| {
                        let rest: Vec<_> = left.iter().filter(|x| *x != c).copied().collect();
                        let mut later = r.nth + 1..was.len();
                        fits(c, r.nth)
                            && match for_each {
                                true => later.all(|n| rest.iter().any(|x| fits(x, n))),
                                false => all_others(&rest, &was[r.nth + 1..]),
                            }
                    };
                    let from: Vec<_> = left.iter().filter(|c| works(c)).copied().collect();
                    if from.is_empty() {
                        r.change_nothing();
                        return true;
                    }
                    if from == [was[r.nth]] {
                        r.nth += 1;
                        continue;
                    }
                    let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                    self.ask(who, Reason::NewTargets, kind);
                    return false;
                }
                r.nth = 0;
            } else if let Some(v) = self.take_entities() {
                r.announced.parts[p].targets[t] = v;
            } else {
                let mut from = self.candidates(r, p, &new);
                let ordered = !part.divided[t].is_empty();
                from.retain(|c| {
                    old.len() > 1 || {
                        let mut new = new.clone();
                        new.push(vec![*c]);
                        self.can_complete(r, p, new)
                    }
                });
                if from.len() < old.len() {
                    // It can't be done. [CR 115.7a]
                    r.change_nothing();
                    return true;
                }
                if !old.is_empty() && from != old {
                    let n = old.len();
                    let kind = Kind::Select { from, min: n, max: n, ordered };
                    self.ask(who, Reason::NewTargets, kind);
                    return false;
                }
            }
            r.at.1 += 1;
        }
    }

    /// Whether this could be the only target of a copy, for each time it says "target".
    /// [CR 707.10d, 707.10e]
    fn aimed(&self, r: &Retarget, at: Entity) -> bool {
        let lists = r.announced.parts.iter().flat_map(|p| &p.targets).filter(|v| !v.is_empty());
        lists.clone().next().is_some()
            && lists.clone().all(|v| v.len() == 1)
            && r.announced.parts.iter().all(|part| {
                let new: Vec<Vec<Entity>> =
                    part.targets.iter().map(|v| v.iter().map(|_| at).collect()).collect();
                (0..new.len()).filter(|t| !new[*t].is_empty()).all(|t| {
                    let before = r.scope_with(new[..t].to_vec());
                    self.legal_targets(&part.body.targets[t], &before, None).contains(&at)
                })
            })
    }
    /// Put copies on the stack whose targets are settled. [CR 707.10]
    fn put_copies(&mut self, f: Box<Run>, copies: Vec<(Option<ObjKind>, Retarget)>) {
        let you = f.scope.you;
        let put = |(kind, mut r): (Option<ObjKind>, Retarget)| {
            r.announced.spent.clear(); // Mana isn't an object. [CR 707.10]
            self.settle_for_whom(&mut r.announced);
            Event::PutOnStack {
                kind: kind.expect("a copy"),
                controller: you,
                side: self.copied_side(r.obj),
                announced: Arc::new(r.announced),
                became: None,
            }
        };
        let events = copies.into_iter().map(put).collect();
        self.go_on(f, events);
    }

    /// Change a single target. False if a question has been asked. [CR 115.7b]
    fn change_one_target(&mut self, who: PlayerId, r: &mut Retarget) -> bool {
        let Some((p, t, i)) = r.only else {
            let mut options = vec![];
            for (part, spec) in r.old.iter().enumerate() {
                for (target, list) in spec.iter().enumerate() {
                    for nth in 0..list.len() {
                        if !self.replacements(r, (part, target, nth)).is_empty() {
                            options.push((part, target, nth));
                        }
                    }
                }
            }
            if options.is_empty() {
                return true;
            }
            let one = (options.len() == 1).then_some(0);
            if let Some(i) = one.or_else(|| self.take_choice()) {
                r.only = Some(options[i]);
                return self.change_one_target(who, r);
            }
            let choice = |(part, target, nth)| Choice::ChangeTarget { part, target, nth };
            let options = options.into_iter().map(choice).collect();
            self.ask(who, Reason::WhichTarget, Kind::Choose { options, reverses: None });
            return false;
        };
        let from = self.replacements(r, (p, t, i));
        let new = match self.take_entities() {
            Some(v) => v[0],
            None if r.to.is_some() && from.len() == 1 => from[0],
            None => {
                let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                self.ask(who, Reason::NewTargets, kind);
                return false;
            }
        };
        r.announced.parts[p].targets[t][i] = new;
        true
    }

    /// What one target can be changed to with all others staying as they are,
    /// without making any of those illegal. [CR 115.7a, 115.7e]
    fn replacements(&self, r: &Retarget, (p, t, i): (usize, usize, usize)) -> Vec<Entity> {
        let (part, old) = (&r.announced.parts[p], &r.old[p]);
        let before = r.scope_with(old[..t].to_vec());
        let mut from = self.legal_targets(&part.body.targets[t], &before, r.not);
        from.retain(|c| {
            let mut new = old.clone();
            new[t][i] = *c;
            let mut later = part.body.targets.iter().zip(old).enumerate().skip(t + 1);
            !old[t].contains(c)
                && self.is_for_them(&r.announced, (p, t, i), *c)
                && r.to.as_ref().is_none_or(|to| to.contains(c))
                && later.all(|(n, (spec, list))| {
                    let legal = |all: &[Vec<Entity>]| {
                        let scope = r.scope_with(all[..n].to_vec());
                        list.iter().map(|e| self.is_legal_target(*e, &spec.what, &scope)).collect()
                    };
                    let (was, is): (Vec<bool>, Vec<bool>) = (legal(old), legal(&new));
                    was.iter().zip(is).all(|(was, is)| is || !was)
                })
        });
        from
    }

    /// What the next target of a part can be, after these new ones.
    fn candidates(&self, r: &Retarget, p: usize, new: &[Vec<Entity>]) -> Vec<Entity> {
        let part = &r.announced.parts[p];
        let t = new.len();
        let (spec, old) = (&part.body.targets[t], &r.old[p]);
        let mut from = self.legal_targets(spec, &r.scope_with(new.to_vec()), r.not);
        from.retain(|c| r.to.as_ref().is_none_or(|to| to.contains(c)));
        match r.how {
            // Several can also change places. [CR 115.7e]
            Change::All if old[t].len() > 1 => {}
            Change::All => from.retain(|c| !old[t].contains(c)),
            // An unchanged target may already be illegal, but not become so.
            Change::New | Change::One => {
                let before = r.scope_with(old[..t].to_vec());
                let stale = |c: &&Entity| !self.is_legal_target(**c, &spec.what, &before);
                let stale: Vec<_> =
                    old[t].iter().filter(stale).filter(|c| !from.contains(c)).copied().collect();
                from.extend(stale);
            }
        }
        from
    }

    /// Whether the rest of the part can be given targets as well.
    fn can_complete(&self, r: &Retarget, p: usize, new: Vec<Vec<Entity>>) -> bool {
        let Some(old) = r.old[p].get(new.len()) else { return true };
        let from = self.candidates(r, p, &new);
        if old.len() != 1 {
            let mut new = new;
            new.push(old.clone());
            return from.len() >= old.len() && self.can_complete(r, p, new);
        }
        from.into_iter().any(|c| {
            let mut new = new.clone();
            new.push(vec![c]);
            self.can_complete(r, p, new)
        })
    }
}
