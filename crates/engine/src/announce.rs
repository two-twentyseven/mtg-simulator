//! Putting spells and abilities on the stack and paying costs
//! (CR 601.2, 602.2, 603.3c–d, 118, 605.3).

use crate::{
    actions::Act,
    card::{
        Ability, Activated, Adjust, Affected, Body, Cant, Condition, Cost, Effect, Filter, Keyword,
        Modify, OtherNumber, Pick, Ref, Slot, Stat, Target, Until, Value,
    },
    decision::{Choice, Form, Kind, Reason},
    eval::{Paying, Producers, Scope},
    event::{Event, Move, MoveCause, simple_move},
    face_down::{MORPH, as_cast},
    frame::Frame,
    kinds::Has,
    limits::{Timing, all_of},
    resolve::{Run, put_counters},
    state::*,
    total::{Changers, Reduction, cheapest, order_matters, pad},
    types::{
        CardType, Color, CounterKind, ENERGY, Entity, LOYALTY, ManaCost, ManaSymbol, ManaType,
        ObjId, PlayerId,
    },
    view::AbilityId,
};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Announce {
    player: PlayerId,
    what: What,
    /// The spell or ability on the stack.
    obj: Option<ObjId>,
    stage: Stage,
    announced: Announced,
    /// The total cost, as far as it is settled. [CR 601.2f]
    cost: Vec<Cost>,
    /// How it may be cast from where it was. [CR 601.3]
    permit: Permit,
    /// The game just before, for casting and activating. [CR 734.1]
    before: Option<Arc<Game>>,
    /// What the mana abilities activated along the way did, for keeping them when
    /// the rest is undone. [CR 734.1]
    journal: Vec<Entry>,
    /// The cards to splice onto it, and for what. [CR 702.47a]
    spliced: Vec<(ObjId, Vec<Cost>)>,
    /// Those settled so far, and whether they are kept.
    settled: BTreeMap<u64, bool>,
    /// By a player with priority, so an effect has to say that they may unless the card is in
    /// their hand.
    seeks: bool,
    /// It is legal only if all mana made on the way is spent on it. [CR 724.7]
    spends_all: bool,
}
impl Announce {
    pub(crate) fn player(&self) -> PlayerId {
        self.player
    }
    pub(crate) fn spend_all(&mut self) {
        self.spends_all = true;
    }
}

/// One batch of events caused by a mana ability.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
struct Entry {
    /// Which activation this belongs to.
    serial: u64,
    /// Whose it is.
    player: PlayerId,
    source: ObjId,
    events: Vec<Event>,
}

/// What something can be cast for from where it is. [CR 118.9, 601.3]
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Permit {
    /// Its mana cost, or its own alternative costs.
    pub usual: bool,
    /// What abilities of the card allow, with another cost or an additional one.
    pub own: Vec<OwnPermit>,
}
/// An ability of the card that lets it be cast in a certain way: `Ability::MayCastFrom`.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct OwnPermit {
    pub ability: usize,
    pub id: AbilityId,
    /// The ability as written, perhaps as a keyword. Not if an effect allows it.
    pub written: Option<Ability>,
    pub paying: Option<Vec<Cost>>,
    pub plus: Vec<Cost>,
    pub name: Option<Slot>,
}
impl Permit {
    pub const USUAL: Permit = Permit { usual: true, own: vec![] };

    /// Only for this, because an effect says so.
    pub fn only(cost: Vec<Cost>, name: Option<Slot>) -> Permit {
        // There is no other way to choose, so which ability it is doesn't matter.
        let id = AbilityId::new(0, 0);
        let paying = Some(cost);
        let own = OwnPermit { ability: 0, id, written: None, paying, plus: vec![], name };
        Permit { usual: false, own: vec![own] }
    }
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub enum What {
    Cast {
        card: ObjId,
        /// "Without paying its mana cost". [CR 118.9]
        free: bool,
        /// As something else than what it is.
        form: Option<Form>,
        timing: Timing,
    },
    Activate {
        source: ObjId,
        which: AbilityId,
        /// It stays the same whatever happens to the source meanwhile. [CR 113.7a]
        ability: Arc<Activated>,
    },
    Trigger(Box<Pending>),
}

/// The lettered steps of CR 601.2.
#[derive(Clone, Copy, Hash, Debug, Serialize, Deserialize)]
enum Stage {
    Propose,
    Modes,
    /// Which cards to splice onto it. [CR 702.47a]
    Splice,
    /// They have been.
    Spliced,
    /// Which cost to pay, of several alternatives. [CR 601.2b, 118.9a]
    Alternative,
    /// Which optional costs to pay as well. [CR 118.8a]
    Optional,
    /// What to pay with, if the cost depends on that. [CR 702.48b, 702.119c]
    Early,
    X,
    /// How to pay for hybrid and Phyrexian mana symbols. [CR 118.13a]
    Symbols,
    /// The targets of one part, for one instance of the word "target".
    Targets(usize, usize),
    Divide(usize, usize),
    Cost,
    Paid,
    /// It has failed. Players choose which mana abilities to undo. [CR 734.1, 734.2]
    Undo,
}

/// Paying a cost. Sets `Game::paid`.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct Pay {
    player: PlayerId,
    scope: Scope,
    /// Still containing symbols that can be paid in several ways.
    cost: Vec<Cost>,
    /// The parts any mana can pay come last.
    mana: Vec<Need>,
    others: Vec<Cost>,
    /// No less mana than this. [CR 601.2f]
    least: usize,
    receipt: Receipt,
    /// Who was chosen to help. [CR 702.132a]
    #[serde(default)]
    assisted_by: Option<PlayerId>,
    stage: PayStage,
}

impl Pay {
    pub(crate) fn player(&self) -> PlayerId {
        self.player
    }
}
impl ManaAbility {
    pub(crate) fn player(&self) -> PlayerId {
        self.player
    }
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
enum PayStage {
    /// [CR 118.13b]
    Symbols,
    /// The same for what makes it cost more. The reductions still have to be applied.
    MoreSymbols(Vec<Reduction>),
    /// Reductions still to be applied. [CR 601.2f]
    Reduce(Vec<Reduction>),
    /// Whether another player may help. [CR 702.132a]
    WhoAssists,
    /// They may activate mana abilities first.
    AssistMana(PlayerId),
    /// Mana abilities may be activated. [CR 601.2g]
    Window,
    /// The other player pays for some of the generic mana: this much so far.
    Assist(PlayerId, Vec<Mana>),
    /// Parts still to pay: 0 is the mana, and n the nth other cost.
    Parts(Vec<usize>),
    /// What was picked so far for the first parts of the mana cost.
    Mana { chosen: Vec<Coin>, left: Vec<usize> },
    /// Paying one of the other costs.
    Other { part: usize, left: Vec<usize> },
    /// A card like something has been discarded, if everybody can see that it was. Then the
    /// other costs. [CR 701.9c]
    Discarded(Vec<usize>),
}

/// Whether it is about what a card is, rather than which card it is.
fn is_characteristic(f: &Filter) -> bool {
    !matches!(f, Filter::This | Filter::Among(_) | Filter::In(_) | Filter::OwnedBy(_))
}

const MANY: usize = 99;

/// Counts the uses of any loyalty ability of a permanent, as if it were an ability
/// at this position. [CR 113.5, 306.5d, 606.3, 209.2]
const ANY_LOYALTY: AbilityId = AbilityId::new(u64::MAX, 0);

/// Mana a player could spend.
enum Sources {
    /// Each entry is one mana that can be any one of these.
    Exact(Vec<Vec<Mana>>),
    /// It depends; the amount is no more than this.
    AtMost(usize),
}

/// What a player could pay with.
pub(crate) struct Means {
    /// Mana abilities that can be activated. [CR 605.3, 605.3a]
    pub abilities: Vec<Choice>,
    sources: Sources,
    /// What changes costs.
    changers: Changers,
}

/// A mana ability someone could use.
struct Maker<'a> {
    this: (ObjId, u32),
    ability: &'a Activated,
    scope: Scope,
    /// What each mana it makes can be, if that is certain and it only has to be tapped.
    exact: Option<Vec<Vec<Mana>>>,
    /// No more mana than this.
    most: usize,
}

/// What one mana of a cost has to be. [CR 107.4]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub(crate) enum Need {
    Type(ManaType),
    /// This type is asked for, but any mana will do.
    Like(ManaType),
    Snow,
    /// Generic mana in a waterbend cost. [CR 701.67b]
    Water,
    Any,
}

impl Need {
    fn met_by(self, m: &Mana) -> bool {
        match self {
            Need::Type(t) => m.kind == t,
            Need::Snow => m.snow,
            Need::Like(_) | Need::Water | Need::Any => true,
        }
    }
}

/// Something that can be tapped or exiled rather than pay a mana.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
struct Helper {
    obj: ObjId,
    exile: bool,
    /// Generic mana of the total cost, and colored mana of these colors.
    any: bool,
    colors: Vec<Color>,
    /// Only for a waterbend cost, unless `any` is set as well.
    water: bool,
    slot: Option<Slot>,
}

impl Helper {
    fn pays_for(&self, need: Need) -> bool {
        match need {
            Need::Any => self.any,
            Need::Water => self.any || self.water,
            Need::Type(t) | Need::Like(t) => self.colors.iter().any(|c| t == (*c).into()),
            Need::Snow => false,
        }
    }
}

/// What pays for one part of a mana cost.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
enum Coin {
    Mana(Mana),
    Help(Helper),
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub struct ManaAbility {
    player: PlayerId,
    obj: ObjId,
    which: AbilityId,
    ability: Arc<Activated>,
    paying: bool,
    /// Tells activations apart: the number of decisions made before it.
    serial: u64,
    /// The game just before, if paying could fail halfway. [CR 734.1]
    before: Option<Arc<Game>>,
}

/// One way to pay for a spell: its mana cost, or something instead. [CR 118.9, 601.2b]
struct Way {
    choice: Choice,
    cost: Vec<Cost>,
    /// The names of the costs that this pays.
    paid: Vec<Slot>,
    /// The ability that lets it be cast in this way, if that is another one.
    by: Option<(Ability, AbilityId)>,
}

/// Where it is remembered which targets were chosen for which player, if there is one for each of
/// several: each player, followed by the target.
pub(crate) fn targets_of_each(part: usize, target: usize) -> Slot {
    format!("#for {part} {target}").as_str().into()
}
/// How a half of a symbol is offered.
fn as_payment(half: ManaSymbol) -> Choice {
    match half {
        ManaSymbol::Generic(n) => Choice::PayGeneric(n),
        ManaSymbol::Colored(c) => Choice::PayMana(c.into()),
        _ => Choice::PayMana(ManaType::Colorless),
    }
}
/// [CR 107.3c]
fn defines_x(what: &What) -> bool {
    matches!(what, What::Activate { ability, .. } if ability.x.is_some())
}

impl Announce {
    /// What has been announced becomes known before the rest is chosen.
    fn announced_so_far(&self, obj: ObjId) -> Event {
        let announced = Arc::new(self.announced.clone());
        Event::Announce { obj, announced, targets: vec![] }
    }
}

/// Reduce the generic mana in a cost by this much, as far as there is any. [CR 118.7a]
fn take_generic(cost: &mut ManaCost, mut less: u32) {
    for symbol in &mut cost.0 {
        if let ManaSymbol::Generic(n) = symbol {
            let off = less.min(*n);
            *n -= off;
            less -= off;
        }
    }
}

/// Abilities of one permanent that can pay for something, with what each mana they make can be.
type Ways = Vec<(Choice, Vec<Vec<Mana>>)>;

impl Game {
    pub(crate) fn mana_ability(&self, player: PlayerId, obj: ObjId, ability: u32) -> ManaAbility {
        let i = ability as usize;
        ManaAbility {
            player,
            obj,
            which: self.chars(obj).ability_id(i),
            ability: self.activated(obj, i).clone(),
            paying: false,
            serial: self.decisions,
            before: None,
        }
    }
    // ---- What can be begun ----

    pub(crate) fn activated(&self, obj: ObjId, ability: usize) -> &Arc<Activated> {
        let found = self.chars(obj).activated().find(|(i, _)| *i == ability);
        found.expect("the ability was offered").1
    }
    pub(crate) fn is_mana_ability(&self, obj: ObjId, ability: u32) -> bool {
        self.activated(obj, ability as usize).is_mana_ability()
    }

    /// The ways to pay for casting a card from what is printed on it: its mana cost
    /// if it has one, and alternative costs. The mana cost itself stays as it is.
    /// [CR 118.6, 118.8d, 118.9, 118.9c, 202.1a]
    // A card without a mana cost has only the alternatives. [CR 118.6, 118.6a]
    fn casting_costs(&self, card: ObjId, scope: &Scope, permit: &Permit) -> Vec<Way> {
        // {3} rather than its mana cost, which is another alternative cost.
        // [CR 118.9a, 702.37c]
        let plain = |choice, cost| Way { choice, cost, paid: vec![], by: None };
        if self.obj(card).face_down.is_some() {
            return vec![plain(Choice::NormalCost, vec![Cost::Mana(MORPH.clone())])];
        }
        let c = self.chars(card);
        let normal = c.mana_cost.clone().map(|m| plain(Choice::NormalCost, vec![Cost::Mana(m)]));
        // Those of the front face are for its back face if they say so. [CR 702.162a, 712.8d]
        let front = self.abilities_to_turn(card);
        let of_front = front.iter().flat_map(|c| c.abilities.iter().enumerate());
        let all = c.abilities.iter().enumerate().map(|x| (c, x));
        let all = all.chain(of_front.map(|x| (&***front.as_ref().expect("it has one"), x)));
        let alternatives = all.filter_map(|(c, (i, a))| match a {
            Ability::AlternativeCost { cost, name, only_if, transformed }
                if *transformed == front.is_some_and(|f| std::ptr::eq(&**f, c))
                    && only_if.as_ref().is_none_or(|c| self.holds(c, scope)) =>
            {
                let paid = name.iter().map(|n| paid_as(n, c.ability_id(i).link)).collect();
                Some(Way { paid, ..plain(Choice::AlternativeCost(i), cost.clone()) })
            }
            _ => None,
        });
        let mut usual: Vec<_> = normal.into_iter().chain(alternatives).collect();
        // Being bestowed is one alternative cost already. [CR 118.9a, 702.103a]
        let bestowed = self.obj(card).is_bestowed();
        if bestowed {
            let bestow = |i| c.keyword_of(i) == Some(Keyword::Bestow);
            usual.retain(|w| matches!(w.choice, Choice::AlternativeCost(i) if bestow(i)));
        }
        let mut out = vec![];
        for own in permit.own.iter().filter(|own| !bestowed || own.paying.is_none()) {
            let by = own.written.clone().map(|a| (a, own.id));
            let paid: Vec<_> = own.name.iter().map(|n| paid_as(n, own.id.link)).collect();
            let choice = Choice::AlternativeCost(own.ability);
            // Only one alternative cost, but any additional ones. [CR 118.9a, 118.9d]
            match &own.paying {
                Some(cost) => {
                    let cost = [&cost[..], &own.plus[..]].concat();
                    out.push(Way { choice, cost, paid, by });
                }
                None => out.extend(usual.iter().map(|w| Way {
                    choice: match w.choice {
                        Choice::AlternativeCost(cost) => Choice::CastWith { by: own.ability, cost },
                        _ => choice,
                    },
                    cost: [&w.cost[..], &own.plus[..]].concat(),
                    paid: [&w.paid[..], &paid[..]].concat(),
                    by: by.clone(),
                })),
            }
        }
        if permit.usual {
            out.splice(..0, usual);
        }
        // "The flashback cost is equal to its mana cost", {X} and all. Without one, it can't
        // be paid. [CR 118.6, 202.1]
        out.retain_mut(|w| {
            w.cost.iter_mut().all(|c| match c {
                Cost::ManaCostOf { of: Ref::This, less } => match &self.chars(card).mana_cost {
                    Some(m) => {
                        let mut m = m.clone();
                        take_generic(&mut m, *less);
                        *c = Cost::Mana(m);
                        true
                    }
                    None => false,
                },
                _ => true,
            })
        });
        out
    }
    /// With these modes. [CR 118.8, 118.9d, 700.2h]
    fn additional_costs(&self, card: ObjId, modes: &[usize], s: &Scope) -> Vec<Cost> {
        let c = self.chars(card);
        let v = c.abilities.iter().enumerate().flat_map(|(i, a)| match a {
            Ability::AdditionalCost(v) => v.iter().map(|x| (c.ability_id(i), x)).collect(),
            _ => vec![],
        });
        // How often is known by now. [CR 702.120a]
        let v = v.flat_map(|(id, c)| match c {
            Cost::Repeat(..) => {
                let once = std::slice::from_ref(c);
                self.concrete(once, &s.clone().given(id)).unwrap_or_else(|| once.to_vec())
            }
            _ => vec![c.clone()],
        });
        let modal = self.modal(card);
        let options = modal.iter().flat_map(|b| &b.modes).map(|m| &m.options);
        let of_modes = options.flat_map(|o| modes.iter().flat_map(|i| o[*i].cost.clone()));
        v.chain(of_modes).collect()
    }
    /// The part of a spell or ability that has modes.
    fn modal(&self, obj: ObjId) -> Option<Arc<Body>> {
        self.bodies(obj, &[], &[]).into_iter().find(|b| b.modes.is_some())
    }
    /// The modes to go by when finding out whether this can be cast at all: any one of them if
    /// they have costs, or else none in particular.
    fn cheapest_modes(&self, card: ObjId, s: &Scope) -> Vec<Vec<usize>> {
        let modal = self.modal(card);
        match modal.as_ref().and_then(|b| b.modes.as_ref()) {
            Some(m) if m.min > 0 && m.options.iter().any(|b| !b.cost.is_empty()) => {
                let legal = |i: &usize| self.can_announce(&m.options[*i], s, None);
                (0..m.options.len()).filter(legal).map(|i| vec![i]).collect()
            }
            _ => vec![vec![]],
        }
    }
    /// Optional costs that may make it possible to pay for a spell, or to cast it now.
    fn helpful_costs(&self, card: ObjId, timing: &Option<Vec<Slot>>) -> Vec<(Slot, Vec<Cost>)> {
        let c = self.chars(card);
        let all = c.abilities.iter().enumerate().filter_map(|(i, a)| match a {
            Ability::OptionalCost { name, cost, .. } => {
                Some((paid_as(name, c.ability_id(i).link), cost.clone()))
            }
            _ => None,
        });
        // "It costs {2} less if it's bargained." [CR 601.2f]
        let makes_cheaper = |name: &Slot| {
            c.abilities.iter().enumerate().any(|(i, a)| {
                let Ability::CostChange(change) = a else { return false };
                let link = c.ability_id(i).link;
                let is =
                    |c: &Condition| matches!(c, Condition::Paid(n) if paid_as(n, link) == *name);
                change.of == Affected::This
                    && matches!(change.by, Adjust::Less { .. } | Adjust::LessLike(_))
                    && change.only_if.iter().flat_map(all_of).any(is)
            })
        };
        let helps = |(name, cost): &(Slot, Vec<Cost>)| match timing {
            Some(names) => names.contains(name),
            None => cost.iter().any(is_early) || makes_cheaper(name),
        };
        all.filter(helps).collect()
    }
    /// Whether this can be paid for a spell, if necessary with an optional cost. `timing` says
    /// which of those has to be paid, if any does.
    fn could_pay_for_spell(
        &self,
        p: PlayerId,
        card: ObjId,
        cost: &[Cost],
        timing: &Option<Vec<Slot>>,
        s: &Scope,
        means: &Means,
    ) -> bool {
        // An alternative cost may be the one that has to be paid. [CR 702.190a]
        let now = timing.as_ref().is_none_or(|names| names.iter().any(|n| s.assumed.contains(n)));
        now && self.could_pay_with(p, cost, s, means)
            || self.helpful_costs(card, timing).into_iter().any(|(name, more)| {
                let assumed = s.assumed.iter().cloned().chain([name]).collect();
                let s = Scope { assumed, ..s.clone() };
                self.could_pay_with(p, &[cost, &more].concat(), &s, means)
            })
    }
    /// Whether these modes can be paid for.
    /// `extra` is what has to be paid for this many of them.
    fn could_pay_modes(
        &self,
        f: &Announce,
        obj: ObjId,
        modes: &[usize],
        s: &Scope,
        extra: &[Cost],
    ) -> bool {
        let What::Cast { free, timing, .. } = f.what else { return true };
        let s = Scope { modes: Some(modes.len() as u32), ..s.clone() };
        let more = self.additional_costs(obj, modes, &s);
        let more = [&more[..], &self.cost_of_timing(&s, timing)[..], extra].concat();
        let means = self.means(f.player);
        let needs = self.costs_for_timing(&s, timing);
        let pays = |c: &[Cost], paid| {
            let s = Scope { assumed: paid, ..s.clone() };
            self.could_pay_for_spell(f.player, obj, c, &needs, &s, &means)
        };
        if free {
            return pays(&more, s.assumed.clone());
        }
        let mut ways = self.casting_costs(obj, &s, &f.permit).into_iter();
        ways.any(|w| pays(&[w.cost, more.clone()].concat(), w.paid))
    }

    /// Whether `p`, who has priority, could cast this. [CR 601.3]
    pub(crate) fn could_cast(
        &self,
        p: PlayerId,
        card: ObjId,
        sorcery_time: bool,
        means: &Means,
        cants: &[(Scope, &Cant)],
    ) -> bool {
        let scope = Scope::new(card, p).paying(Paying::Cast);
        let Some(timing) = self.casting_time(&scope, sorcery_time) else { return false };
        let of_timing = self.cost_of_timing(&scope, timing);
        let needs = self.costs_for_timing(&scope, timing);
        self.may_begin(&scope, cants)
            && self.cheapest_modes(card, &scope).iter().any(|modes| {
                let more = self.additional_costs(card, modes, &scope);
                let ways = self.casting_costs(card, &scope, &self.permit(p, card)).into_iter();
                ways.into_iter().any(|w| {
                    let cost = [&w.cost[..], &more[..], &of_timing[..]].concat();
                    let scope = Scope { assumed: w.paid, ..scope.clone() };
                    self.has_targets_to_cast(card, &scope)
                        && self.could_pay_for_spell(p, card, &cost, &needs, &scope, means)
                })
            })
    }
    /// Whether nothing would stop `p`, who has priority, from beginning to cast this from their
    /// hand. Whether they could go through with it doesn't matter. [CR 116.2f, 702.62a, 702.62c]
    pub(crate) fn could_begin_to_cast(&self, p: PlayerId, card: ObjId) -> bool {
        let scope = Scope::new(card, p).paying(Paying::Cast);
        !self.chars(card).is(CardType::Land)
            && self.casting_time(&scope, self.is_sorcery_time(p)).is_some()
            && self.may_begin(&scope, &self.cants_for(p))
    }
    /// The keyword abilities for whose costs this spell is cast. [CR 702.185c]
    pub(crate) fn paid_for(&self, spell: ObjId) -> Vec<Keyword> {
        let c = self.chars(spell);
        let Some(a) = &self.obj(spell).announced else { return vec![] };
        let words = c.abilities.iter().enumerate().filter_map(|(i, x)| match x {
            Ability::AlternativeCost { name: Some(name), .. }
                if a.paid.contains_key(&paid_as(name, c.ability_id(i).link)) =>
            {
                c.keyword_of(i)
            }
            _ => None,
        });
        words.collect()
    }
    /// A card exiled face down is turned face up just before it is played. [CR 406.3a]
    pub(crate) fn turn_up_to_play(&mut self, card: ObjId) {
        let o = self.obj(card);
        if o.zone == Zone::Exile && o.face_down.is_some() {
            self.commit(vec![Event::TurnFaceUp { obj: card, x: None }]);
        }
    }
    /// [CR 305.1, 305.4]
    /// With this side up. [CR 712.9]
    pub(crate) fn play_land(&mut self, p: PlayerId, card: ObjId, side: u8) {
        self.turn_up_to_play(card);
        let m = Move { side, ..Move::new(card, Zone::Battlefield, MoveCause::PlayLand) };
        self.propose(vec![Event::Move(m.controlled(p))]);
    }
    /// The same for a player with priority, whom an effect may let play it from where it is.
    /// [CR 400.7i, 611.3d]
    pub(crate) fn step_land(&mut self, player: PlayerId, card: ObjId, side: u8) {
        let all = match side {
            0 => self.permissions(player, card),
            n => self.with_form(card, Form::Side(n)).permissions(player, card),
        };
        let i = match self.take_choice() {
            Some(i) => i,
            None if all.len() < 2 => 0,
            None => {
                self.frames.push(Frame::Land { player, card, side });
                let options = all.iter().map(|p| p.choice()).collect();
                let kind = Kind::Choose { options, reverses: None };
                return self.ask_about(player, Reason::Permission, kind, Some(card));
            }
        };
        let Some(by) = all.get(i) else { return self.play_land(player, card, side) };
        let (used, being) = by.used(self, card);
        self.turn_up_to_play(card);
        let m = Move { side, being, ..Move::new(card, Zone::Battlefield, MoveCause::PlayLand) };
        let played = Event::Move(m.controlled(player));
        self.propose([played].into_iter().chain(used).collect());
    }
    /// Whether an instruction to cast it for what `permit` says can be followed. When it is
    /// cast doesn't matter. [CR 608.2g]
    pub(crate) fn could_cast_as(&self, p: PlayerId, card: ObjId, permit: &Permit) -> bool {
        if let Cow::Owned(g) = self.as_played(p, card) {
            return g.could_cast_as(p, card, permit);
        }
        self.could_cast_so(p, card, permit)
    }
    /// The same, with the card just as it is now, which can be face down.
    pub(crate) fn could_cast_so(&self, p: PlayerId, card: ObjId, permit: &Permit) -> bool {
        let scope = Scope::new(card, p).paying(Paying::Cast);
        let means = self.means(p);
        !self.chars(card).is(CardType::Land)
            && self.may_begin(&scope, &self.cants_for(p))
            && self.cheapest_modes(card, &scope).iter().any(|modes| {
                let more = self.additional_costs(card, modes, &scope);
                self.casting_costs(card, &scope, permit).into_iter().any(|w| {
                    let cost = [&w.cost[..], &more[..]].concat();
                    self.has_targets_to_cast(card, &Scope { assumed: w.paid, ..scope.clone() })
                        && self.could_pay_for_spell(p, card, &cost, &None, &scope, &means)
                })
            })
    }
    /// Without paying the mana cost. [CR 118.9d, 608.2g]
    pub(crate) fn could_cast_free(&self, p: PlayerId, card: ObjId) -> bool {
        if let Cow::Owned(g) = self.as_played(p, card) {
            return g.could_cast_free(p, card);
        }
        let scope = Scope::new(card, p).paying(Paying::Cast);
        !self.chars(card).is(CardType::Land)
            && self.may_begin(&scope, &self.cants_for(p))
            && self.has_targets_to_cast(card, &scope)
            && self
                .cheapest_modes(card, &scope)
                .iter()
                .any(|m| self.could_pay(p, &self.additional_costs(card, m, &scope), &scope))
    }
    /// Whether a player who casts this "if able" without paying its mana cost, and could, has to.
    /// Nobody has to use mana abilities, or to show that they have a certain card in a hidden
    /// zone. [CR 118.3c, 118.8c]
    pub(crate) fn must_cast_free(&self, p: PlayerId, card: ObjId) -> bool {
        let scope = Scope::new(card, p).paying(Paying::Cast);
        let pool = Means {
            abilities: vec![],
            sources: self.sources(p, std::iter::empty()),
            changers: self.cost_changers(),
        };
        let pays = |costs: &[Cost]| {
            !costs.iter().any(|c| c.asks_for_hidden_quality())
                && self.could_pay_for_spell(p, card, costs, &None, &scope, &pool)
        };
        self.cheapest_modes(card, &scope)
            .iter()
            .any(|m| pays(&self.additional_costs(card, m, &scope)))
    }
    fn has_targets_to_cast(&self, card: ObjId, scope: &Scope) -> bool {
        let all = self.bodies(card, &[], &scope.assumed);
        all.iter().all(|b| self.can_announce(b, scope, None))
    }

    /// Abilities other than mana abilities that `p` can activate. [CR 602.2, 602.5, 701.2a]
    pub(crate) fn activations(
        &self,
        p: PlayerId,
        sorcery_time: bool,
        means: &Means,
        cants: &[(Scope, &Cant)],
    ) -> Vec<Choice> {
        let mut out = vec![];
        for obj in self.usable_by(p) {
            for (i, a) in self.chars(obj).activated() {
                let which = self.chars(obj).ability_id(i);
                let mut scope = Scope::new(obj, p).given(which).paying(Paying::activating(
                    a,
                    self.chars(obj),
                    Some(i),
                ));
                if let Some(x) = &a.x {
                    // The least that it can be, if that depends on an opponent.
                    let with = |p: PlayerId| {
                        let slots = a.opponent.iter().map(|s| (s.clone(), vec![p.into()]));
                        Scope { slots: slots.collect(), ..scope.clone() }
                    };
                    let each = self.opponents_of(p).filter(|_| a.opponent.is_some());
                    let each: Vec<_> = each.map(|p| self.count(x, &with(p))).collect();
                    let least = each.into_iter().min();
                    scope.x = least.unwrap_or_else(|| self.count(x, &scope)) as i32;
                }
                if !a.is_mana_ability()
                    && (sorcery_time || !a.sorcery_speed)
                    && (!a.is_loyalty() || sorcery_time && self.may_use_loyalty(p, obj))
                    && self.may_use(&scope, i, a)
                    && !self.is_forbidden(cants, &scope, true)
                    && self
                        .activation_cost(a, &scope)
                        .is_some_and(|cost| self.could_pay_with(p, &cost, &scope, means))
                    && self.can_announce(&a.body, &scope, None)
                {
                    out.push(Choice::Activate { obj, ability: i as u32 });
                }
            }
        }
        out
    }

    /// With "its mana cost" as mana. It can't be paid if there is none. [CR 118.6, 702.1a]
    fn activation_cost<'a>(&self, a: &'a Activated, s: &Scope) -> Option<Cow<'a, [Cost]>> {
        if a.cost.iter().any(|c| matches!(c, Cost::ManaCostOf { .. })) {
            return self.concrete(&a.cost, s).map(Cow::Owned);
        }
        Some(Cow::Borrowed(&a.cost))
    }

    /// Mana abilities that can be activated only with priority. [CR 602.5e]
    pub(crate) fn instant_mana(&self, p: PlayerId, means: &Means) -> Vec<Choice> {
        let mut out = vec![];
        for obj in self.usable_by(p) {
            // [CR 304.5]
            for (i, a) in self.chars(obj).activated().filter(|(_, a)| a.as_instant) {
                let scope = Scope::new(obj, p).paying(Paying::MANA);
                if a.is_mana_ability()
                    && self.may_use(&scope, i, a)
                    && !self.is_forbidden(&self.cants(), &scope, true)
                    && self.could_pay_with(p, &a.cost, &scope, means)
                {
                    out.push(Choice::Activate { obj, ability: i as u32 });
                }
            }
        }
        out
    }

    /// Objects whose abilities `p` may activate if they work there. [CR 301.5d, 602.2, 801.6]
    fn usable_by(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + use<'_> {
        let own = [&self.player(p).hand, &self.player(p).graveyard];
        let emblems = self.command.iter().filter(move |o| self.obj(**o).controller == Some(p));
        // Cards that say so can be used in the command zone, by their owner. [CR 113.6b, 109.4]
        let there = |o: &&ObjId| {
            let o = self.obj(**o);
            matches!(o.kind, ObjKind::Card(_)) && o.controller.is_none()
        };
        let leaders = self.command.iter().filter(there).filter(move |o| self.obj(**o).owner == p);
        let anybodys = move |o: &ObjId| {
            self.obj(*o).controller != Some(p)
                && self.chars(*o).activated().any(|(_, a)| a.anybody)
                && self.in_range(p, (*o).into())
        };
        let others = self.battlefield.iter().copied().filter(anybodys);
        let own = own.into_iter().flatten().chain(emblems).chain(leaders).copied();
        self.controlled_by(p).chain(own).chain(others)
    }

    /// Whether its instructions about when and where allow it now. [CR 602.5, 602.5b, 602.5c]
    fn may_use(&self, s: &Scope, index: usize, a: &Activated) -> bool {
        let used = self.times_used(s.source, self.chars(s.source).ability_id(index));
        let o = self.obj(s.source);
        o.works_in(a.zone)
            && (a.anybody || o.controller.is_none_or(|p| p == s.you))
            && a.per_turn.is_none_or(|limit| used < limit)
            && (!a.once || !self.is_spent(s, index))
            && a.only_if.as_ref().is_none_or(|c| self.holds(c, s))
    }

    /// Whether it has been activated, if that can be done only once, and nothing says that it is
    /// as though it hadn't been. [CR 609.4, 702.177a]
    fn is_spent(&self, s: &Scope, index: usize) -> bool {
        let c = self.chars(s.source);
        let word = c.keyword_of(index);
        self.obj(s.source).spent.contains(&c.ability_id(index))
            && !self.working(&[Has::AsThoughUnused]).any(|w| {
                matches!(w.ability, Ability::AsThoughUnused { word: like, only_if }
                    if word.is_some_and(|w| w.is(*like))
                        && w.scope().you == s.you
                        && only_if.as_ref().is_none_or(|c| self.holds(c, &w.scope())))
            })
    }

    /// Whether there are enough legal targets, as far as can be told before X is
    /// chosen. [CR 601.2c, 700.2a, 700.2c]
    /// `not` is the spell or ability itself, once it is on the stack. [CR 115.5]
    fn can_announce(&self, body: &Body, s: &Scope, not: Option<ObjId>) -> bool {
        let own = s.clone().for_body(body);
        self.can_target(&body.targets, &own, not)
            && body.modes.as_ref().is_none_or(|m| {
                let legal = m.options.iter().filter(|b| self.can_announce(b, s, not)).count();
                legal >= if m.repeat { m.min.min(1) } else { m.min } as usize
            })
    }

    /// Whether these can be chosen, after the ones already in the scope.
    fn can_target(&self, specs: &[Target], s: &Scope, not: Option<ObjId>) -> bool {
        let Some((t, rest)) = specs.split_first() else { return true };
        // Whether a choice leaves enough for later ones. [CR 601.5]
        let from = self.legal_targets(t, s, not);
        let min = self.count(&t.min, s);
        if min > from.len() {
            return false;
        }
        let with = |chosen: Vec<Entity>| {
            let targets = s.targets.iter().cloned().chain([chosen]).collect();
            self.can_target(rest, &Scope { targets, ..s.clone() }, not)
        };
        if rest.iter().any(Target::depends) && min == 1 {
            return from.into_iter().any(|e| with(vec![e]));
        }
        with(from.into_iter().take(min).collect())
    }

    /// `not` is the spell or ability itself. [CR 115.5]
    pub(crate) fn legal_targets(&self, t: &Target, s: &Scope, not: Option<ObjId>) -> Vec<Entity> {
        let mut v = self.find(&t.what, s);
        v.retain(|e| not.is_none_or(|o| *e != Entity::Object(o)) && !self.is_on_other_stack(*e));
        if !v.is_empty() {
            let hidden = self.hidden_from(s);
            v.retain(|e| !self.is_hidden(*e, &hidden));
        }
        v
    }
    fn is_controlled(&self, e: Entity, by: PlayerId) -> bool {
        e.object().is_some_and(|o| self.obj(o).controller.unwrap_or(self.obj(o).owner) == by)
    }
    /// Of the targets of a spell or ability that has one for each of several players, those that
    /// the player they were chosen for doesn't control any more are illegal. [CR 608.2b]
    pub(crate) fn is_still_theirs(&self, e: Entity, chosen: Option<&Vec<Entity>>) -> bool {
        let Some(chosen) = chosen else { return true };
        let theirs = |x: &Entity| x.player().is_some_and(|p| self.is_controlled(e, p));
        let at = chosen.iter().position(|x| *x == e);
        at.is_some_and(|i| chosen[..i].iter().rfind(|x| x.player().is_some()).is_some_and(theirs))
    }
    /// Whether this could be the nth target of a spell or ability that has one for each of several
    /// players: the player that one was chosen for has to control it. [CR 115.7a]
    pub(crate) fn is_for_them(
        &self,
        a: &Announced,
        (p, t, nth): (usize, usize, usize),
        e: Entity,
    ) -> bool {
        let Some(chosen) = a.slots.get(&targets_of_each(p, t)) else { return true };
        let mut at = (0..chosen.len()).filter(|i| chosen[*i].player().is_none());
        let of = at.nth(nth).and_then(|i| chosen[..i].iter().rev().find_map(|x| x.player()));
        of.is_some_and(|q| self.is_controlled(e, q))
    }
    /// The same after targets have been changed: whom each new one is for. [CR 608.2b]
    pub(crate) fn settle_for_whom(&self, a: &mut Announced) {
        for (p, part) in a.parts.iter().enumerate() {
            for (t, now) in part.targets.iter().enumerate() {
                let Some(chosen) = a.slots.get_mut(&targets_of_each(p, t)) else { continue };
                let at: Vec<_> =
                    (0..chosen.len()).filter(|i| chosen[*i].player().is_none()).collect();
                for (i, e) in at.into_iter().zip(now) {
                    let Some(o) = e.object().filter(|_| chosen[i] != *e) else { continue };
                    chosen[i] = *e;
                    let o = self.obj(o);
                    if let Some(q) = chosen[..i].iter_mut().rfind(|x| x.player().is_some()) {
                        *q = o.controller.unwrap_or(o.owner).into();
                    }
                }
            }
        }
    }
    /// Which of these players makes a choice for what somebody announces. If there are several,
    /// these are the options they have. [CR 601.7a, 602.3a, 700.2e]
    fn who_chooses(
        &mut self,
        a: &mut Announced,
        slot: Slot,
        by: &Ref,
        s: &Scope,
    ) -> Result<PlayerId, Vec<Choice>> {
        let settled = a.slots.get(&slot).and_then(|v| v.first()?.player());
        if let Some(who) = settled {
            return Ok(who);
        }
        let all = self.choosers(by, s);
        let who = match all[..] {
            [one] => Some(one),
            _ => self.take_choice().and_then(|i| all.get(i).copied()),
        };
        let who = who.ok_or_else(|| all.into_iter().map(Choice::Player).collect::<Vec<_>>())?;
        a.slots.insert(slot, vec![who.into()]);
        Ok(who)
    }

    /// Whether something that is a target already still can be. [CR 608.2b]
    pub(crate) fn is_legal_target(&self, e: Entity, what: &[Filter], s: &Scope) -> bool {
        let there = self.matches(e, what, s) && !self.is_on_other_stack(e);
        there && !self.is_hidden(e, &self.hidden_from(s))
    }

    // ---- Announcing ----

    pub(crate) fn announce(&mut self, player: PlayerId, what: What, before: Option<Arc<Game>>) {
        let permit = match &what {
            What::Cast { card, form: Some(form @ Form::Side(_)), .. } => {
                self.with_form(*card, *form).permit(player, *card)
            }
            What::Cast { card, .. } => self.permit(player, *card),
            _ => Permit::USUAL,
        };
        let casts = matches!(what, What::Cast { free: false, .. });
        self.announce_as(player, what, before, permit);
        if let Some(Frame::Announce(f)) = self.frames.last_mut() {
            f.seeks = casts;
        }
    }
    pub(crate) fn announce_as(
        &mut self,
        player: PlayerId,
        what: What,
        before: Option<Arc<Game>>,
        permit: Permit,
    ) {
        if let What::Cast { card, .. } = what
            && !matches!(what, What::Cast { form: Some(Form::FaceDown), .. })
        {
            self.turn_up_to_play(card);
        }
        let announced = match &what {
            What::Trigger(t) => Announced {
                cause: Some(t.cause.clone()),
                slots: t.slots.clone(),
                x: t.x,
                ..Announced::default()
            },
            What::Cast { form: Some(Form::Bestowed), .. } => {
                Announced { bestowed: true, ..Announced::default() }
            }
            _ => Announced::default(),
        };
        let stage = Stage::Propose;
        self.frames.push(Frame::Announce(Box::new(Announce {
            player,
            what,
            permit,
            obj: None,
            stage,
            announced,
            cost: vec![],
            before,
            spliced: vec![],
            journal: vec![],
            settled: BTreeMap::new(),
            seeks: false,
            spends_all: false,
        })));
    }

    /// The scope for choices about an object on the stack.
    pub(crate) fn stack_scope(&self, obj: ObjId, a: &Announced) -> Scope {
        let o = self.obj(obj);
        let (source, given, this) = match &o.kind {
            ObjKind::Ability(x) => (x.source, x.given, x.index),
            _ => (obj, 0, None),
        };
        let scope = Scope {
            x: a.x.unwrap_or(0),
            cause: a.cause.clone().unwrap_or_default(),
            slots: a.slots.clone(),
            given,
            this,
            ..Scope::new(source, o.controller.unwrap_or(o.owner))
        };
        // It can change while the ability is on the stack. [CR 107.3c]
        if let ObjKind::Ability(ability) = &o.kind
            && !ability.triggered
            && let Some(x) = &ability.x
        {
            let targets = a.parts.first().map(|p| p.targets.clone()).unwrap_or_default();
            let x = self.count(x, &Scope { targets, ..scope.clone() }) as i32;
            return Scope { x, ..scope };
        }
        scope
    }

    /// The steps in order. [CR 601.2, 602.1a, 602.1e, 602.2b, 603.3c]
    pub(crate) fn step_announce(&mut self, mut f: Box<Announce>) {
        let Some(obj) = f.obj else { return self.propose_object(f) };
        let paying = match &f.what {
            What::Cast { .. } => Paying::Cast,
            What::Activate { source, which, ability } => {
                let c = self.chars(*source);
                Paying::activating(ability, c, c.position(*which))
            }
            What::Trigger(_) => Paying::Else,
        };
        let scope = self.stack_scope(obj, &f.announced).paying(paying);
        let player = f.player;
        match f.stage {
            Stage::Propose => unreachable!("done before there is an object"),
            // [CR 601.2b, 700.2, 700.2a, 700.2b, 700.2d]
            Stage::Modes => {
                let body = self.modal(obj);
                f.stage = Stage::Splice;
                let Some(m) = body.as_ref().and_then(|b| b.modes.as_ref()) else {
                    let all = self.bodies(obj, &[], &[]);
                    f.announced.parts = all.into_iter().map(part).collect();
                    return self.frames.push(Frame::Announce(f));
                };
                // [CR 700.2e]
                let mut player = player;
                if m.by != Ref::You && !m.options.is_empty() {
                    match self.who_chooses(&mut f.announced, "chooser".into(), &m.by, &scope) {
                        Ok(who) => player = who,
                        Err(none) if none.is_empty() => return self.fail(*f),
                        Err(options) => {
                            f.stage = Stage::Modes;
                            self.frames.push(Frame::Announce(f));
                            let kind = Kind::Choose { options, reverses: None };
                            return self.ask(player, Reason::WhoChooses, kind);
                        }
                    }
                }
                let chosen = &f.announced.modes;
                let n = chosen.len() as u32;
                let abilities = &self.chars(obj).abilities;
                let more = |a: &Ability| matches!(a, Ability::AdditionalCost(_));
                let costs_vary = m.options.iter().any(|b| !b.cost.is_empty())
                    || m.max > 1 && abilities.iter().any(more);
                // Only as far as they can be paid for. [CR 700.2h, 702.120a]
                // Choices that are only possible with a cost that is chosen later. [CR 601.4]
                let other = self.other_number(&f, obj);
                let with_cost = |modes: &[usize]| {
                    other.as_ref().is_some_and(|(number, name, cost)| {
                        let n = modes.len() as u32;
                        let s = Scope { assumed: vec![name.clone()], ..scope.clone() };
                        n <= number.max && self.could_pay_modes(&f, obj, modes, &s, cost)
                    })
                };
                let affordable = |i: &usize| {
                    let modes: Vec<_> = chosen.iter().copied().chain([*i]).collect();
                    n < m.max && (!costs_vary || self.could_pay_modes(&f, obj, &modes, &scope, &[]))
                        || with_cost(&modes)
                };
                let legal = |i: &usize| self.can_announce(&m.options[*i], &scope, Some(obj));
                let mut options: Vec<_> = (0..m.options.len())
                    .filter(|i| m.repeat || !chosen.contains(i))
                    .filter(|i| {
                        let paws = chosen.iter().chain([i]).map(|i| m.options[*i].paws);
                        m.paws.is_none_or(|most| paws.sum::<u32>() <= most)
                    })
                    .filter(|i| legal(i) && affordable(i))
                    .map(Choice::Mode)
                    .collect();
                // [CR 702.42a]
                let every: Vec<_> = (0..m.options.len()).collect();
                let all_for = abilities.iter().enumerate().find_map(|(i, a)| match a {
                    Ability::AllModes { name } if n == 0 && every.iter().all(legal) => {
                        let name = paid_as(name, self.chars(obj).ability_id(i).link);
                        let s = Scope { assumed: vec![name.clone()], ..scope.clone() };
                        let able = matches!(f.what, What::Cast { .. })
                            && self.could_pay_modes(&f, obj, &every, &s, &[]);
                        able.then_some(name)
                    }
                    _ => None,
                });
                if all_for.is_some() {
                    options.push(Choice::AllModes);
                }
                let enough = n >= m.min
                    || other.as_ref().is_some_and(|(o, ..)| n >= o.min) && with_cost(chosen);
                if !enough && options.is_empty() {
                    return self.fail(*f);
                }
                let choice = if options.is_empty() {
                    Choice::Done
                } else {
                    if enough {
                        options.push(Choice::Done);
                    }
                    let Some(i) = self.take_choice() else {
                        f.stage = Stage::Modes;
                        self.frames.push(Frame::Announce(f));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::Mode, kind);
                    };
                    options[i]
                };
                if let Choice::Mode(i) = choice {
                    f.announced.modes.push(i);
                    f.stage = Stage::Modes;
                } else {
                    if choice == Choice::AllModes {
                        f.announced.modes = every;
                        f.announced.paid.extend(all_for.map(|name| (name, 1)));
                    }
                    // Carried out in printed order. [CR 700.2d, 608.2c, 702.42b]
                    f.announced.modes.sort_unstable();
                    let all = self.bodies(obj, &f.announced.modes, &[]);
                    f.announced.parts = all.into_iter().map(part).collect();
                    if let What::Cast { .. } = f.what {
                        let known = f.announced_so_far(obj);
                        self.frames.push(Frame::Announce(f));
                        return self.propose(vec![known]);
                    }
                }
                self.frames.push(Frame::Announce(f));
            }
            // All at once, in the order in which they were chosen. [CR 601.2b, 702.47b]
            Stage::Splice => {
                let offered = self.spliceable(&f, obj, &scope);
                if !offered.is_empty() {
                    let choice = |(card, _): &(ObjId, _)| Choice::Splice(*card);
                    let mut options: Vec<_> = offered.iter().map(choice).collect();
                    options.push(Choice::Done);
                    let Some(i) = self.take_choice() else {
                        self.frames.push(Frame::Announce(f));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::Splice, kind);
                    };
                    if let Some(chosen) = offered.into_iter().nth(i) {
                        f.spliced.push(chosen);
                        return self.frames.push(Frame::Announce(f));
                    }
                }
                if f.spliced.is_empty() {
                    f.stage = Stage::Alternative;
                    return self.frames.push(Frame::Announce(f));
                }
                let cards: Vec<_> = f.spliced.iter().map(|(card, _)| *card).collect();
                f.announced.spliced = self.texts_of(&cards).concat();
                f.stage = Stage::Spliced;
                let known = f.announced_so_far(obj);
                self.frames.push(Frame::Announce(f));
                self.propose(vec![Event::Reveal { cards, to: PlayerSet::ALL }, known]);
            }
            // Its text says more now. [CR 702.47b, 702.47c, 702.47d]
            Stage::Spliced => {
                let all = self.bodies(obj, &f.announced.modes, &[]);
                f.announced.parts = all.into_iter().map(part).collect();
                f.stage = Stage::Alternative;
                self.frames.push(Frame::Announce(f));
            }
            // [CR 601.2b, 118.9a, 118.9b]
            Stage::Alternative => {
                f.stage = Stage::Optional;
                let mut events = vec![];
                match &f.what {
                    What::Trigger(_) | What::Cast { free: true, .. } => {}
                    What::Activate { ability, .. } => match self.activation_cost(ability, &scope) {
                        Some(cost) => f.cost = cost.into_owned(),
                        None => return self.fail(*f),
                    },
                    What::Cast { timing, .. } => {
                        let more = self.further_costs(&f, obj, &scope);
                        let mut ways = self.casting_costs(obj, &scope, &f.permit);
                        let needs = self.costs_for_timing(&scope, *timing);
                        let means = self.means(player);
                        ways.retain(|w| {
                            let scope = Scope { assumed: w.paid.clone(), ..scope.clone() };
                            let cost = [&w.cost[..], &more[..]].concat();
                            self.targets_exist(&f, obj, &scope)
                                && self
                                    .could_pay_for_spell(player, obj, &cost, &needs, &scope, &means)
                        });
                        let i = match self.take_choice() {
                            Some(i) => i,
                            None if ways.is_empty() => return self.fail(*f),
                            None if ways.len() == 1 => 0,
                            None => {
                                f.stage = Stage::Alternative;
                                self.frames.push(Frame::Announce(f));
                                let options = ways.into_iter().map(|w| w.choice).collect();
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(player, Reason::WhichCost, kind);
                            }
                        };
                        let way = ways.swap_remove(i);
                        // What lets a card be cast still applies to the spell. [CR 400.7g]
                        let has = |(a, id): &(Ability, AbilityId)| {
                            let c = self.chars(obj);
                            let mut all = c.abilities.iter().enumerate();
                            all.any(|(i, x)| x == a && c.ability_id(i).link == id.link)
                        };
                        if let Some((by, id)) = way.by.filter(|by| !has(by)) {
                            let gain = [Modify::Gain(vec![by])];
                            let s = Scope::new(obj, player).given(id);
                            events = self.begin_lasting(vec![obj], &gain, &Until::Forever, &s);
                        }
                        f.cost = way.cost;
                        if !way.paid.is_empty() {
                            for name in way.paid {
                                *f.announced.paid.entry(name).or_default() += 1;
                            }
                            events.push(f.announced_so_far(obj));
                        }
                    }
                }
                self.frames.push(Frame::Announce(f));
                if !events.is_empty() {
                    self.propose(events);
                }
            }
            // [CR 601.2b, 118.8, 118.8a, 118.8b, 604.5]
            Stage::Optional => {
                if let What::Cast { timing, .. } = f.what {
                    let offered = self.optional_costs(obj, player, &f, &scope);
                    if !offered.is_empty() {
                        let mut options: Vec<_> =
                            offered.iter().map(|(i, ..)| Choice::OptionalCost(*i)).collect();
                        if self.can_do_without(&f, obj, timing, &offered, &scope) {
                            options.push(Choice::Done);
                        }
                        let Some(i) = self.take_choice() else {
                            self.frames.push(Frame::Announce(f));
                            let kind = Kind::Choose { options, reverses: None };
                            return self.ask(player, Reason::OptionalCosts, kind);
                        };
                        if let Some((_, name, cost)) = offered.into_iter().nth(i) {
                            *f.announced.paid.entry(name).or_default() += 1;
                            f.cost.extend(cost);
                            // What it does and to what may depend on it. [CR 702.33g]
                            let known = f.announced_so_far(obj);
                            self.frames.push(Frame::Announce(f));
                            return self.propose(vec![known]);
                        }
                    }
                    if self.owed(&f, obj).is_some() {
                        return self.fail(*f);
                    }
                    f.cost.extend(self.further_costs(&f, obj, &scope));
                    f.cost.extend(self.cost_of_timing(&scope, timing));
                }
                f.stage = Stage::Early;
                self.frames.push(Frame::Announce(f));
            }
            // [CR 601.2b, 702.48b, 702.119c]
            Stage::Early => {
                let Some(i) = f.cost.iter().position(is_early) else {
                    f.stage = Stage::X;
                    return self.frames.push(Frame::Announce(f));
                };
                let mut from = self.early_candidates(player, &f.cost, i, &scope);
                from.retain(|o| {
                    let (cost, s) = chosen_early(&f.cost, i, *o, &scope);
                    self.could_pay(player, &cost, &s)
                });
                let one = match from[..] {
                    [] => return self.fail(*f),
                    [one] => one,
                    _ => match self.take_objects() {
                        Some(v) => v.first().copied(),
                        None => {
                            self.frames.push(Frame::Announce(f));
                            // Without any, if that is possible.
                            let min = usize::from(from.iter().all(Option::is_some));
                            let from = from.into_iter().flatten().map(Entity::Object).collect();
                            let kind = Kind::Select { from, min, max: 1, ordered: false };
                            return self.ask(player, Reason::PayCost, kind);
                        }
                    },
                };
                let (cost, s) = chosen_early(&f.cost, i, one, &scope);
                (f.cost, f.announced.slots) = (cost, s.slots);
                let known = f.announced_so_far(obj);
                self.frames.push(Frame::Announce(f));
                self.propose(vec![known]);
            }
            // [CR 601.2b, 107.3a, 107.3b]
            Stage::X => {
                if let What::Activate { ability, .. } = &f.what
                    && let Some(slot) = ability.opponent.clone()
                {
                    let whom = self.who_chooses(&mut f.announced, slot, &Ref::Opponents, &scope);
                    if let Err(options) = whom {
                        let kind = Kind::Choose { options, reverses: None };
                        self.frames.push(Frame::Announce(f));
                        return self.ask(player, Reason::Opponent, kind);
                    }
                }
                if f.cost.iter().any(uses_x) && !defines_x(&f.what) {
                    let Some(x) = self.take_number() else {
                        let max = self.x_limit(player, &f.cost, &scope);
                        self.frames.push(Frame::Announce(f));
                        return self.ask(player, Reason::X, Kind::Number { min: 0, max });
                    };
                    // Also what variable costs refer to later. [CR 607.2j]
                    f.announced.x = Some(x as i32);
                }
                f.stage = Stage::Symbols;
                self.frames.push(Frame::Announce(f));
            }
            // [CR 601.2b, 107.4e, 107.4f, 118.13a]
            Stage::Symbols => {
                if self.settle_symbols(player, &mut f.cost, &mut f.announced.for_life, &scope) {
                    // Its text may depend on what is paid. [CR 702.96a]
                    f.announced = self.with_current_text(obj, &f.announced);
                    f.stage = Stage::Targets(0, 0);
                }
                // Asking doesn't depend on the frame being there already.
                self.frames.push(Frame::Announce(f));
            }
            // For spells and abilities alike. [CR 115.1a, 115.1c, 115.1d]
            // [CR 601.2c, 603.3d, 115.3]
            Stage::Targets(p, t) => {
                let Some(part) = f.announced.parts.get(p) else {
                    f.stage = Stage::Cost;
                    let announced = Arc::new(f.announced.clone());
                    let targets = announced.parts.iter().flat_map(|p| &p.targets).flatten();
                    let targets = targets.copied().collect();
                    self.frames.push(Frame::Announce(f));
                    return self.propose(vec![Event::Announce { obj, announced, targets }]);
                };
                let Some(spec) = part.body.targets.get(t).cloned() else {
                    f.stage = Stage::Targets(p + 1, 0);
                    return self.frames.push(Frame::Announce(f));
                };
                let scope = Scope { targets: part.targets.clone(), ..scope }.for_body(&part.body);
                let mut from = self.legal_targets(&spec, &scope, Some(obj));
                let mut min = self.count(&spec.min, &scope);
                let rest = &part.body.targets[t + 1..];
                if rest.iter().any(Target::depends) && spec.max == Value::N(1) {
                    // Only those that leave something for the others.
                    from.retain(|e| {
                        let targets = part.targets.iter().cloned().chain([vec![*e]]).collect();
                        self.can_target(rest, &Scope { targets, ..scope.clone() }, Some(obj))
                    });
                }
                let mut max = self.count(&spec.max, &scope).min(from.len());
                if let Some(total) = &spec.divide {
                    max = max.min(self.count(total, &scope)); // [CR 601.2d]
                }
                if min > max {
                    return self.fail(*f);
                }
                if max == 0 {
                    f.announced.parts[p].targets.push(vec![]);
                    f.announced.parts[p].divided.push(vec![]);
                    f.stage = Stage::Targets(p, t + 1);
                    return self.frames.push(Frame::Announce(f));
                }
                // [CR 601.7, 601.7a, 601.7b, 602.3, 602.3a, 602.3b]
                let slot = format!("#chooser {p} {t}").as_str().into();
                let by = spec.by.as_ref();
                let by = by.map(|by| self.who_chooses(&mut f.announced, slot, by, &scope));
                if let Some(Err(options)) = &by
                    && !options.is_empty()
                {
                    let kind = Kind::Choose { options: options.clone(), reverses: None };
                    self.frames.push(Frame::Announce(f));
                    return self.ask(player, Reason::WhoChooses, kind);
                }
                let by = by.and_then(Result::ok).unwrap_or(player);
                // [CR 801.5a]
                from.retain(|e| self.reaches(by, scope.source, *e));
                max = max.min(from.len());
                if min > max {
                    return self.fail(*f);
                }
                // One after the other for each of several players. [CR 608.2f]
                let slot = targets_of_each(p, t);
                let mut one_each = f.announced.slots.get(&slot).cloned().unwrap_or_default();
                if let Some(who) = &spec.each {
                    let mut who = self.ref_players(who, &scope);
                    who.retain(|q| !one_each.contains(&(*q).into()));
                    who.retain(|q| from.iter().any(|e| self.is_controlled(*e, *q)));
                    let Some(q) = who.first() else {
                        let chosen = one_each.into_iter().filter(|e| e.object().is_some());
                        f.announced.parts[p].targets.push(chosen.collect());
                        f.stage = Stage::Divide(p, t);
                        return self.frames.push(Frame::Announce(f));
                    };
                    from.retain(|e| self.is_controlled(*e, *q));
                    one_each.push((*q).into());
                    max = max.min(1);
                }
                // Those that an effect says have to be among them are chosen first. [CR 601.2c]
                let first = Slot::from(format!("#must {p} {t}").as_str());
                let mut must = f.announced.slots.get(&first).cloned().unwrap_or_default();
                from.retain(|e| !must.contains(e));
                (min, max) = (min.saturating_sub(must.len()), max - must.len());
                let needed = self.needed_targets(&f, obj, (p, t), by, (&from, &must, max));
                let forced = !needed.is_empty();
                if forced {
                    // Nobody has to choose a target if there can be none. [CR 601.2c]
                    (from, min) = (needed, min.min(1));
                    if max > 1 {
                        max = 1;
                    }
                }
                let chosen = if max == 0 { Some(vec![]) } else { self.take_entities() };
                let Some(mut chosen) = chosen else {
                    self.frames.push(Frame::Announce(f));
                    let kind = Kind::Select { from, min, max, ordered: false };
                    return self.ask(by, Reason::Targets, kind);
                };
                if forced && spec.each.is_none() && !chosen.is_empty() {
                    must.extend(chosen);
                    f.announced.slots.insert(first, must);
                    return self.frames.push(Frame::Announce(f));
                }
                f.announced.slots.remove(&first);
                chosen.splice(0..0, must);
                if spec.each.is_some() {
                    one_each.extend(chosen);
                    f.announced.slots.insert(slot, one_each);
                } else {
                    f.announced.parts[p].targets.push(chosen);
                    f.stage = Stage::Divide(p, t);
                }
                self.frames.push(Frame::Announce(f));
            }
            // [CR 601.2d]
            Stage::Divide(p, t) => {
                let part = &mut f.announced.parts[p];
                let among = part.targets[t].clone();
                let shares = match &part.body.targets[t].divide {
                    Some(total) if !among.is_empty() => match self.take_division() {
                        Some(shares) => shares,
                        None => {
                            let total = self.count(total, &scope) as u32;
                            self.frames.push(Frame::Announce(f));
                            let kind = Kind::Divide {
                                total,
                                among,
                                min_each: 1,
                                ranks: vec![],
                                most: vec![],
                            };
                            return self.ask(player, Reason::DivideAmongTargets, kind);
                        }
                    },
                    _ => vec![],
                };
                part.divided.push(shares);
                f.stage = Stage::Targets(p, t + 1);
                self.frames.push(Frame::Announce(f));
            }
            // [CR 601.2f]
            Stage::Cost => {
                match f.what {
                    // It is on the stack.
                    What::Trigger(_) => return self.propose(self.deeds(player, obj, &f.announced)),
                    // [CR 601.2e, 601.6]
                    What::Cast { timing, .. } if !self.is_legal_spell(&scope, timing) => {
                        return self.fail(*f);
                    }
                    _ => {}
                }
                let cost = f.cost.clone();
                f.stage = Stage::Paid;
                self.frames.push(Frame::Announce(f));
                self.pay(player, &cost, scope);
            }
            Stage::Undo => self.undo(f),
            // [CR 601.2i]
            Stage::Paid => {
                let Some(receipt) = self.paid.take() else { return self.fail(*f) };
                let made = |m: &Mana| f.journal.iter().any(|e| e.source == m.source);
                if f.spends_all && self.player(player).mana.iter().any(made) {
                    return self.fail(*f);
                }
                self.trigger_on_spending(&receipt.spent, &scope);
                f.announced.spent = receipt.spent;
                f.announced.slots.extend(receipt.slots);
                let deeds = self.deeds(player, obj, &f.announced);
                // What another player pays isn't what this one spends. [CR 700.14, 702.132a]
                let spent = f.announced.spent.len() as u32 - receipt.helped;
                let (what, announced) = (f.what, Arc::new(f.announced));
                let mut events = vec![Event::Announce { obj, announced, targets: vec![] }];
                match what {
                    What::Cast { .. } => {
                        events.push(Event::SpellCast { spell: obj });
                        let before = self.player(player).expended;
                        if spent > 0 {
                            events.push(Event::Expend { player, before, now: before + spent });
                        }
                    }
                    What::Activate { source, which, ability } => {
                        let word = self.word_for(source, which);
                        let loyalty = ability.is_loyalty();
                        events.push(Event::Activated { player, source, word, loyalty });
                        if self.present(source).is_none() {
                            events.extend(deeds);
                            return self.propose(events);
                        }
                        let once = ability.once;
                        events.push(Event::Used { obj: source, ability: which, once, done: None });
                        if ability.is_loyalty() {
                            let ability = ANY_LOYALTY;
                            events.push(Event::Used {
                                obj: source,
                                ability,
                                once: false,
                                done: None,
                            });
                        }
                    }
                    _ => {}
                }
                events.extend(deeds);
                self.propose(events);
            }
        }
    }

    /// Of the targets that could be chosen now, those of which one has to be, so that as many
    /// effects as possible are obeyed that say that something must be a target. None if there is no
    /// such effect, or if a later target can still be the one. `most` are still to be chosen.
    /// [CR 601.2c, 603.3d]
    fn needed_targets(
        &self,
        f: &Announce,
        obj: ObjId,
        (p, t): (usize, usize),
        by: PlayerId,
        (from, now, most): (&[Entity], &[Entity], usize),
    ) -> Vec<Entity> {
        let trigger = matches!(f.what, What::Trigger(_));
        let rules = self.working(&[Has::Must]).filter_map(|w| match w.ability {
            Ability::Must { what: crate::card::Must::Target { who, what, triggers }, only_if }
                if *triggers || !trigger =>
            {
                let s = w.scope();
                let holds = only_if.as_ref().is_none_or(|c| self.holds(c, &s));
                (holds && self.ref_players(who, &s).contains(&by)).then_some((&what[..], s))
            }
            _ => None,
        });
        let rules: Vec<(&[Filter], Scope)> = rules.collect();
        if rules.is_empty() || most == 0 {
            return vec![];
        }
        let fits = |e: Entity| {
            let which = rules.iter().enumerate();
            let which = which.filter(|(_, (what, s))| self.has_qualities(e, what, s));
            which.fold(0u64, |bits, (i, _)| bits | 1 << i.min(63))
        };
        let before = f.announced.parts.iter().flat_map(|p| p.targets.iter().flatten()).chain(now);
        let done = before.fold(0, |bits, e| bits | fits(*e));
        let kinds = |from: &[Entity]| -> Vec<u64> {
            let mut v: Vec<_> = from.iter().map(|e| fits(*e)).filter(|k| *k != 0).collect();
            v.sort();
            v.dedup();
            v
        };
        // What the other targets can still see to. Those that depend on this one might not.
        let (part, others) = (&f.announced.parts[p], &f.announced.parts[p + 1..]);
        let rest = part.body.targets[t + 1..].iter().map(|spec| (part, spec));
        let rest =
            rest.chain(others.iter().flat_map(|p| p.body.targets.iter().map(move |s| (p, s))));
        let mut later = vec![];
        for (part, spec) in rest.filter(|(_, spec)| !spec.depends() && spec.by.is_none()) {
            let s = self.stack_scope(obj, &f.announced);
            let s = Scope { targets: part.targets.clone(), ..s }.for_body(&part.body);
            let most = self.count(&spec.max, &s);
            later.push((kinds(&self.legal_targets(spec, &s, Some(obj))), most));
        }
        // The most that can be obeyed with so many more of these, and then with the later ones.
        fn best(kinds: &[u64], done: u64, most: usize, later: &[(Vec<u64>, usize)]) -> u32 {
            let more = kinds.iter().filter(|k| **k & !done != 0 && most > 0);
            let more = more.map(|k| best(kinds, done | k, most - 1, later)).max();
            let without = match later {
                [] => done.count_ones(),
                [(kinds, most), later @ ..] => best(kinds, done, *most, later),
            };
            more.map_or(without, |n| n.max(without))
        }
        let each: Vec<_> = from.iter().map(|e| (*e, fits(*e))).collect();
        let kinds = kinds(from);
        let all = best(&kinds, done, most, &later);
        if all == best(&[], done, 0, &later) {
            return vec![];
        }
        let good = |k: u64| k & !done != 0 && best(&kinds, done | k, most - 1, &later) == all;
        each.into_iter().filter(|(_, k)| good(*k)).map(|(e, _)| e).collect()
    }

    /// Whether there are targets for the modes chosen, with the costs that `s` takes to be paid.
    /// [CR 601.2c, 702.33g]
    fn targets_exist(&self, f: &Announce, obj: ObjId, s: &Scope) -> bool {
        let all = self.bodies(obj, &f.announced.modes, &s.assumed);
        all.iter().all(|b| self.can_target(&b.targets, &s.clone().for_body(b), Some(obj)))
    }

    /// Whether a spell can still be cast without any more of the optional costs `offered`.
    fn can_do_without(
        &self,
        f: &Announce,
        obj: ObjId,
        timing: Timing,
        offered: &[(usize, Slot, Vec<Cost>)],
        s: &Scope,
    ) -> bool {
        let paid = |name: &Slot| f.announced.paid.contains_key(name);
        if self.costs_for_timing(s, timing).is_some_and(|v| !v.iter().any(paid))
            || self.owed(f, obj).is_some()
        {
            return false;
        }
        let more = || {
            let more = self.further_costs(f, obj, s);
            [&f.cost[..], &more[..], &self.cost_of_timing(s, timing)[..]].concat()
        };
        !offered.iter().any(|(_, _, c)| c.iter().any(is_early))
            || self.could_pay(f.player, &more(), s)
    }
    /// What could be chosen for the `i`th part of a cost, which is chosen early. Nothing is one
    /// of these if it says "up to".
    fn early_candidates(
        &self,
        p: PlayerId,
        cost: &[Cost],
        i: usize,
        s: &Scope,
    ) -> Vec<Option<ObjId>> {
        let pick = cost[i].pick().expect("it is early");
        let all = self.payment_candidates(p, &cost[i], pick, s).into_iter().map(Some);
        all.chain(pick.optional.then_some(None)).collect()
    }

    /// Its additional costs, and those of the cards spliced onto it. [CR 601.2f, 702.47a]
    fn further_costs(&self, f: &Announce, obj: ObjId, s: &Scope) -> Vec<Cost> {
        let mut out = self.additional_costs(obj, &f.announced.modes, s);
        out.extend(self.owed(f, obj).into_iter().flat_map(|(_, cost)| cost));
        out.extend(f.spliced.iter().flat_map(|(_, cost)| cost.clone()));
        out
    }
    /// The other number of modes that can be chosen for this spell if an optional cost will be
    /// paid, and that cost. [CR 601.4]
    fn other_number(&self, f: &Announce, obj: ObjId) -> Option<(OtherNumber, Slot, Vec<Cost>)> {
        let What::Cast { .. } = f.what else { return None };
        let number = self.modal(obj)?.modes.as_ref()?.if_paid.clone()?;
        let c = self.chars(obj);
        c.abilities.iter().enumerate().find_map(|(i, a)| match a {
            Ability::OptionalCost { name, cost, .. } if *name == number.name => {
                Some((number.clone(), paid_as(name, c.ability_id(i).link), cost.clone()))
            }
            _ => None,
        })
    }
    /// The optional cost that has to be paid because of how many modes were chosen, until it is.
    /// [CR 601.4]
    fn owed(&self, f: &Announce, obj: ObjId) -> Option<(Slot, Vec<Cost>)> {
        let (_, name, cost) = self.other_number(f, obj)?;
        let body = self.modal(obj)?;
        let usual = body.modes.as_ref().map(|m| m.min..=m.max)?;
        let as_usual = usual.contains(&(f.announced.modes.len() as u32));
        (!as_usual && !f.announced.paid.contains_key(&name)).then_some((name, cost))
    }
    /// The cards that can still be spliced onto a spell, and for what.
    /// [CR 612.10, 702.47a, 702.47b]
    fn spliceable(&self, f: &Announce, obj: ObjId, s: &Scope) -> Vec<(ObjId, Vec<Cost>)> {
        let What::Cast { free, .. } = f.what else { return vec![] };
        let mut out = vec![];
        for &card in &self.player(f.player).hand {
            if f.spliced.iter().any(|(o, _)| *o == card) {
                continue;
            }
            for a in &self.chars(card).abilities {
                let Ability::Splice { onto, cost } = a else { continue };
                if !self.has_qualities(obj.into(), onto, &Scope::new(card, f.player)) {
                    continue;
                }
                let more = [&self.further_costs(f, obj, s)[..], &cost[..]].concat();
                let mut ways = match free {
                    true => vec![vec![]],
                    false => {
                        self.casting_costs(obj, s, &f.permit).into_iter().map(|w| w.cost).collect()
                    }
                };
                // It may take an optional cost that makes the spell cheaper.
                let plain = (vec![], s.clone());
                let options = self.optional_costs(obj, f.player, f, s).into_iter();
                let options = options
                    .map(|(_, name, cost)| (cost, Scope { assumed: vec![name], ..s.clone() }));
                let options: Vec<_> = std::iter::once(plain).chain(options).collect();
                ways.retain(|w| {
                    let pays = |(extra, s): &(Vec<Cost>, Scope)| {
                        self.could_pay(f.player, &[&w[..], &more[..], &extra[..]].concat(), s)
                    };
                    options.iter().any(pays)
                });
                let bodies = self.chars(card).spells();
                if !ways.is_empty() && bodies.iter().all(|b| self.can_announce(b, s, Some(obj))) {
                    out.push((card, cost.clone()));
                }
            }
        }
        out
    }

    /// Optional costs that can still be added.
    fn optional_costs(
        &self,
        obj: ObjId,
        p: PlayerId,
        f: &Announce,
        scope: &Scope,
    ) -> Vec<(usize, crate::card::Slot, Vec<Cost>)> {
        let more = self.further_costs(f, obj, scope);
        let owed = self.owed(f, obj);
        let abilities = self.chars(obj).abilities.iter().enumerate();
        abilities
            .filter_map(|(i, a)| match a {
                Ability::OptionalCost { name, cost, repeat } => {
                    let name = paid_as(name, self.chars(obj).ability_id(i).link);
                    let mut all = [&f.cost[..], &more[..]].concat();
                    if owed.as_ref().is_none_or(|(owed, _)| *owed != name) {
                        all.extend(cost.clone());
                    }
                    let assumed = Scope { assumed: vec![name.clone()], ..scope.clone() };
                    let able = (*repeat || !f.announced.paid.contains_key(&name))
                        && self.targets_exist(f, obj, &assumed)
                        && self.could_pay(p, &all, &assumed);
                    able.then(|| (i, name, cost.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// "Its mana cost" as mana, or nothing if it has none and so can't be paid.
    /// [CR 107.3h, 118.6]
    pub(crate) fn concrete(&self, cost: &[Cost], s: &Scope) -> Option<Vec<Cost>> {
        let one = |c: &Cost| {
            if let Cost::Generic(n) = c {
                let n = self.count(n, s) as u32;
                return Some(Cost::Mana(ManaCost(vec![ManaSymbol::Generic(n)])));
            }
            let Cost::ManaCostOf { of, less } = c else { return Some(c.clone()) };
            let of = *self.ref_objects(of, s).first()?;
            let mut cost = self.chars(of).mana_cost.clone()?;
            let on_stack = self.obj(of).zone == Zone::Stack;
            let x = if on_stack { self.x_of(of) } else { 0 };
            for symbol in &mut cost.0 {
                if *symbol == ManaSymbol::X {
                    *symbol = ManaSymbol::Generic(x as u32);
                }
            }
            take_generic(&mut cost, *less);
            Some(Cost::Mana(cost))
        };
        let mut out = vec![];
        for c in cost {
            let Cost::Repeat(times, all) = c else {
                out.push(one(c)?);
                continue;
            };
            let (times, all) = (self.count(times, s) as i32, self.concrete(all, s)?);
            for mut c in all {
                match &mut c {
                    // Different ones, chosen together.
                    Cost::Sacrifice(p)
                    | Cost::Discard(p)
                    | Cost::Exile(p)
                    | Cost::PutInGraveyard(p)
                    | Cost::TapUntapped(p)
                    | Cost::Return(p)
                    | Cost::Reveal(p) => {
                        p.count = Value::Times(times, Box::new(p.count.clone()));
                        out.push(c);
                    }
                    Cost::Life(n)
                    | Cost::Mill(n)
                    | Cost::Draw(n)
                    | Cost::GainLife { amount: n, .. } => {
                        *n = Value::Times(times, Box::new(n.clone()));
                        out.push(c);
                    }
                    _ => out.extend(std::iter::repeat_n(c, times.max(0) as usize)),
                }
            }
        }
        Some(out)
    }

    /// The highest X worth offering: more can't be paid for.
    pub(crate) fn x_limit(&self, p: PlayerId, cost: &[Cost], s: &Scope) -> u32 {
        let means = self.means(p);
        let with_x = |c: &Cost| matches!(c, Cost::Mana(m) | Cost::Waterbend(m) if m.0.contains(&ManaSymbol::X));
        let limit = match &means.sources {
            _ if !cost.iter().any(with_x) => MANY,
            // Reductions may take care of the rest.
            Sources::Exact(v) => v.len().saturating_add(MANY),
            Sources::AtMost(n) => n.saturating_add(MANY),
        };
        // Paying for less is never harder.
        let can = |x: usize| {
            let s = Scope { x: x as i32, ..s.clone() };
            self.could_pay_with(p, cost, &s, &means)
        };
        let (mut yes, mut no) = (0, limit.min(9999) + 1);
        while yes + 1 < no {
            let x = yes.midpoint(no);
            *(if can(x) { &mut yes } else { &mut no }) = x;
        }
        yes as u32
    }

    /// Settle how to pay for symbols that can be paid in several ways, one at a
    /// time. False if a question has been asked. [CR 107.4e, 107.4f]
    fn settle_symbols(
        &mut self,
        p: PlayerId,
        cost: &mut Vec<Cost>,
        for_life: &mut u32,
        s: &Scope,
    ) -> bool {
        loop {
            unfold(cost);
            let Some((c, i, all)) = open_part(cost) else { return true };
            let settled = |way: Choice| {
                let mut cost = cost.clone();
                settle(&mut cost, c, i, way);
                cost
            };
            let mut options = all.clone();
            options.retain(|w| self.could_pay(p, &settled(*w), s));
            if options.is_empty() {
                options = all; // It will turn out to be illegal.
            }
            let way = match self.take_choice() {
                Some(i) => options[i],
                None if options.len() == 1 => options[0],
                None => {
                    let kind = Kind::Choose { options, reverses: None };
                    self.ask(p, Reason::HowToPay, kind);
                    return false;
                }
            };
            *for_life += u32::from(way == Choice::PayLife);
            *cost = settled(way);
        }
    }

    /// Create the object on the stack.
    /// [CR 112.1, 601.2a, 602.2a, 603.3, 701.5a, 701.5b, 405.1, 405.2, 405.4]
    fn propose_object(&mut self, mut f: Box<Announce>) {
        if let Stage::Propose = f.stage {
            let mut because = (None, None);
            if let (true, What::Cast { card, form, .. }) = (f.seeks, &f.what) {
                let (card, form) = (*card, *form);
                let all = match form {
                    Some(form) => self.with_form(card, form).permissions(f.player, card),
                    None => self.permissions(f.player, card),
                };
                let mut options: Vec<_> = all.iter().map(|p| p.choice()).collect();
                if !options.is_empty() && !f.permit.own.is_empty() {
                    options.push(Choice::Cast(card));
                }
                let i = match self.take_choice() {
                    Some(i) => i,
                    None if options.len() < 2 => 0,
                    None => {
                        let kind = Kind::Choose { options, reverses: None };
                        let player = f.player;
                        self.frames.push(Frame::Announce(f));
                        return self.ask_about(player, Reason::Permission, kind, Some(card));
                    }
                };
                match all.get(i) {
                    Some(by) => {
                        f.permit = Permit::USUAL;
                        because = by.used(self, card);
                    }
                    None => f.permit.usual &= options.is_empty(),
                }
            }
            let on_stack = |ability: StackAbility, became| Event::PutOnStack {
                kind: ObjKind::Ability(Arc::new(ability)),
                controller: f.player,
                announced: Arc::new(f.announced.clone()),
                side: 0,
                became,
            };
            let event = match &f.what {
                // Turned face down before it is put there. [CR 708.4]
                What::Cast { card, form, .. } => Event::Move(Move {
                    face_down: (*form == Some(Form::FaceDown)).then(|| as_cast(self.chars(*card))),
                    bestowed: *form == Some(Form::Bestowed),
                    side: if let Some(Form::Side(n)) = form { *n } else { 0 },
                    being: because.1,
                    ..Move::new(*card, Zone::Stack, MoveCause::Cast).controlled(f.player)
                }),
                What::Activate { source, which, ability } => {
                    let a = StackAbility {
                        triggered: false,
                        x: ability.x.clone(),
                        whole: Some(Ability::Activated(ability.clone())),
                        ..StackAbility::new(*source, ability.body.clone(), None, Some(*which))
                    };
                    on_stack(a, None)
                }
                What::Trigger(t) => on_stack(t.ability.clone(), Some(t.id)),
            };
            let mut events = vec![event];
            events.extend(because.0);
            if let What::Activate { source, which, .. } = f.what {
                events.extend(self.begins_to_activate(f.player, source, which));
            }
            if let What::Cast { card, timing, form, .. } = f.what {
                let s = Scope::new(card, f.player).paying(Paying::Cast);
                f.announced.own_time = match form {
                    Some(form @ Form::Side(_)) if timing != Timing::Normal => {
                        self.with_form(card, form).is_own_time(&s, timing)
                    }
                    _ => self.is_own_time(&s, timing),
                };
                f.announced.cast_from = Some(self.obj(card).zone);
                f.announced.was = self.chars(card).designations;
            }
            f.stage = Stage::Modes;
            self.frames.push(Frame::Announce(f));
            return self.propose(events);
        }
        f.obj = self.committed.iter().find_map(|e| match e {
            Event::Move(Move { became, .. }) | Event::PutOnStack { became, .. } => *became,
            _ => None,
        });
        assert!(f.obj.is_some(), "it was put on the stack");
        self.frames.push(Frame::Announce(f));
    }

    /// A card with an ability being activated in a hidden zone is revealed. What keyword ability
    /// it is counts from now on. [CR 602.2a, 702.177b]
    fn begins_to_activate(&self, player: PlayerId, source: ObjId, which: AbilityId) -> Vec<Event> {
        let hidden = self.obj(source).zone.is_hidden();
        let reveal = hidden.then(|| Event::Reveal { cards: vec![source], to: PlayerSet::ALL });
        let word = self.word_for(source, which);
        let begins = word.map(|word| Event::Activating { player, word });
        reveal.into_iter().chain(begins).collect()
    }
    /// The keyword ability that this one is, or is a part of.
    fn word_for(&self, source: ObjId, which: AbilityId) -> Option<Keyword> {
        let c = self.chars(source);
        c.position(which).and_then(|i| c.keyword_of(i))
    }

    /// What a spell or ability is announced with and then does: the chosen modes instead of
    /// what has modes, once there are any. `assumed` are costs that are taken to be paid.
    pub(crate) fn bodies(&self, obj: ObjId, modes: &[usize], assumed: &[Slot]) -> Vec<Arc<Body>> {
        let all = match &self.obj(obj).kind {
            ObjKind::Ability(a) => vec![a.body.clone()],
            _ => self.chars(obj).spells(),
        };
        // [CR 702.96a, 702.96b, 702.148a, 702.148b]
        let c = self.chars(obj);
        let changes = c.abilities.iter().enumerate().filter_map(|(i, a)| match a {
            Ability::Static(s) => {
                let link = c.ability_id(i).link;
                matches!(&s.only_if, Some(Condition::Paid(name))
                    if assumed.contains(&paid_as(name, link)))
                .then_some(&s.does)
            }
            _ => None,
        });
        let changes: Vec<_> = if assumed.is_empty() {
            vec![]
        } else {
            let textual = |m: &&Modify| matches!(m, Modify::EachTarget | Modify::NoBrackets);
            changes.flatten().filter(textual).collect()
        };
        let change =
            |b: Arc<Body>| changes.iter().fold(b, |b, m| Arc::new(crate::words::changed(&b, m)));
        let all = all.into_iter().map(change);
        all.flat_map(|b| match &b.modes {
            Some(m) if !modes.is_empty() => modes.iter().map(|i| m.options[*i].clone()).collect(),
            _ => vec![b],
        })
        .collect()
    }

    /// It can't go on. A spell or activated ability is undone; a triggered ability
    /// is removed from the stack. [CR 734.1, 603.3c, 603.3d]
    fn fail(&mut self, f: Announce) {
        if f.before.is_none() {
            return self.propose(vec![Event::Cease { obj: f.obj.unwrap() }]);
        }
        self.frames.push(Frame::Announce(Box::new(Announce { stage: Stage::Undo, ..f })));
    }

    /// Ask about each mana ability whether it is undone too, unless that is settled
    /// by the rules; then go back. [CR 734.1]
    fn undo(&mut self, mut f: Box<Announce>) {
        // An ability comes before those whose mana was spent on it.
        let before = f.before.clone().expect("checked in `fail`");
        let pools = before.players.iter().zip(0..);
        let spent = pools.flat_map(|(p, i)| mana_spent_on(&f.journal, PlayerId(i), &p.mana));
        let spent: Vec<_> = spent.collect();
        let settled = |s: &u64| f.settled.contains_key(s);
        let ready = |e: &&Entry| {
            let mut on = spent.iter().filter(|(from, _)| *from == e.serial);
            !settled(&e.serial) && on.all(|(_, on)| settled(on))
        };
        if let Some(e) = f.journal.iter().filter(ready).min_by_key(|e| e.serial) {
            let mut mine = f.journal.iter().filter(|x| x.serial == e.serial);
            let must_stay = mine.any(|x| x.events.iter().any(|e| self.irreversible(e)))
                || spent.iter().any(|(from, on)| *from == e.serial && f.settled[on]);
            let (serial, source, player) = (e.serial, e.source, e.player);
            let keep = must_stay
                || match self.take_choice() {
                    Some(i) => i == 1,
                    None => {
                        self.frames.push(Frame::Announce(f));
                        let options = vec![Choice::Undo(source), Choice::Keep(source)];
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::UndoMana, kind);
                    }
                };
            f.settled.insert(serial, keep);
            return self.frames.push(Frame::Announce(f));
        }
        self.go_back_to(before);
        for e in f.journal {
            if f.settled[&e.serial] {
                self.commit_again(e.events);
                self.recheck_priority();
            }
        }
    }
    /// Whether an event can't be undone. [CR 734.1]
    fn irreversible(&self, e: &Event) -> bool {
        match e {
            // Coins and dice too: they could be tried until the result is right.
            Event::Shuffle { .. } | Event::Coin { .. } | Event::Die { .. } => true,
            Event::Reveal { cards, .. } => cards.iter().any(|c| self.obj(*c).zone == Zone::Library),
            Event::Move(m) => {
                let from_library = self.obj(m.obj).zone == Zone::Library;
                m.to == Zone::Library || from_library && m.to != Zone::Stack
            }
            _ => false,
        }
    }

    /// If these events are part of a mana ability activated while announcing
    /// something, note them there.
    pub(crate) fn note_mana_events(&mut self, events: &[Event]) {
        let serial = |f: &Frame| match f {
            Frame::ManaAbility(m) => Some((m.serial, m.obj, m.player)),
            Frame::Run(r) => r.serial(),
            _ => None,
        };
        let at = |f: &Frame| matches!(f, Frame::Announce(a) if a.before.is_some());
        let Some(i) = self.frames.iter().rposition(at) else { return };
        let mut above = self.frames[i..].iter().rev();
        let Some((serial, source, player)) = above.find_map(serial) else { return };
        let Frame::Announce(a) = &mut self.frames[i] else { unreachable!() };
        a.journal.push(Entry { serial, player, source, events: events.to_vec() });
    }

    /// Everything is undone, except that it took decisions. Random numbers are not
    /// reused, and `sample` may have changed the cards.
    pub(crate) fn go_back_to(&mut self, before: Arc<Game>) {
        // Whoever has conceded since then has left for good. [CR 104.3a]
        let conceded = |p: &PlayerId| {
            self.player(*p).lost == Some(LossReason::Conceded) && before.player(*p).lost.is_none()
        };
        let conceded: Vec<_> = self.each_seat().filter(conceded).collect();
        *self = Game {
            log: std::mem::take(&mut self.log),
            decisions: self.decisions,
            cards: self.cards.clone(),
            rng: self.rng.clone(),
            shufflers: std::mem::take(&mut self.shufflers),
            ..Arc::unwrap_or_clone(before)
        };
        // The cards can be others in a sampled game.
        self.objects.unsettle();
        self.apply_layers();
        for player in conceded {
            self.commit(vec![Event::LoseGame { player, reason: LossReason::Conceded }]);
        }
    }

    // ---- Paying ----

    /// Start paying; `Game::paid` says how it went once this is done.
    pub(crate) fn pay(&mut self, player: PlayerId, cost: &[Cost], scope: Scope) {
        self.paid = None;
        if !self.is_playing(player) {
            return; // [CR 800.4f]
        }
        self.frames.push(Frame::Pay(Box::new(Pay {
            player,
            scope,
            cost: cost.to_vec(),
            mana: vec![],
            others: vec![],
            least: 0,
            receipt: Receipt::default(),
            assisted_by: None,
            stage: PayStage::Symbols,
        })));
    }

    // What is done to pay can be replaced; then the cost has still been paid. [CR 118.11]
    // [CR 601.2g, 601.2h, 118.3, 118.3a, 118.3c]
    pub(crate) fn step_pay(&mut self, mut f: Box<Pay>) {
        let player = f.player;
        match &mut f.stage {
            // [CR 118.13b]
            PayStage::Symbols => {
                if self.settle_symbols(player, &mut f.cost, &mut 0, &f.scope) {
                    // From here on the total is fixed, whatever happens to the things
                    // that change it. [CR 601.2f, 601.8, 602.4]
                    let mut left = vec![];
                    if f.scope.paying != Paying::Else {
                        let all = self.cost_changers().costs;
                        f.cost.extend(self.increases(&all, &f.scope, false));
                        left = self.reductions(&all, &f.scope, false);
                        f.least = self.least_mana(&all, &f.scope, false);
                    }
                    f.stage = PayStage::MoreSymbols(left);
                }
                self.frames.push(Frame::Pay(f));
            }
            PayStage::MoreSymbols(left) => {
                let left = left.clone();
                if self.settle_symbols(player, &mut f.cost, &mut 0, &f.scope) {
                    (f.mana, f.others) = split_cost(&f.cost, f.scope.x as usize);
                    f.stage = PayStage::Reduce(left);
                }
                self.frames.push(Frame::Pay(f));
            }
            // [CR 601.2f, 118.7]
            PayStage::Reduce(left) => {
                // [CR 118.7e]
                let mana = &f.mana;
                let open = left.iter().enumerate().find_map(|(n, r)| Some((n, r.halves(mana)?)));
                if let Some((n, (i, halves))) = open {
                    let half = match halves[..] {
                        [only] => only,
                        _ => {
                            let Some(which) = self.take_choice() else {
                                let options = halves.into_iter().map(as_payment).collect();
                                self.frames.push(Frame::Pay(f));
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(player, Reason::ReduceBy, kind);
                            };
                            halves[which]
                        }
                    };
                    left[n].settle(i, half);
                    return self.frames.push(Frame::Pay(f));
                }
                if order_matters(&f.mana, left) {
                    let Some(i) = self.take_choice() else {
                        let choice =
                            |r: &Reduction| Choice::Reduce { source: r.source, ability: r.ability };
                        let options = left.iter().map(choice).collect();
                        self.frames.push(Frame::Pay(f));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::ReductionOrder, kind);
                    };
                    left.remove(i).apply(&mut f.mana);
                    return self.frames.push(Frame::Pay(f));
                }
                cheapest(&mut f.mana, std::mem::take(left));
                pad(&mut f.mana, f.least);
                self.loosen(&mut f.mana, &f.scope);
                let helps = self.has_assist(&f.scope) && f.mana.contains(&Need::Any);
                f.stage = if helps { PayStage::WhoAssists } else { PayStage::Window };
                self.frames.push(Frame::Pay(f));
            }
            // [CR 702.132a]
            PayStage::WhoAssists => {
                // [CR 801.5a]
                let near = |p: &PlayerId| *p != player && self.in_range(player, (*p).into());
                let others: Vec<_> = self.apnap().filter(near).collect();
                f.stage = match self.take_choice() {
                    Some(i) => others.get(i).map_or(PayStage::Window, |p| PayStage::AssistMana(*p)),
                    None => {
                        self.frames.push(Frame::Pay(f));
                        let mut options: Vec<_> = others.into_iter().map(Choice::Player).collect();
                        options.push(Choice::Done);
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::WhoAssists, kind);
                    }
                };
                self.frames.push(Frame::Pay(f));
            }
            // [CR 702.132a]
            PayStage::AssistMana(by) => {
                let by = *by;
                f.assisted_by = Some(by);
                let mut options = self.mana_abilities(by);
                options.push(Choice::Done);
                match self.take_choice().map(|i| options[i]) {
                    None if options.len() > 1 => {
                        self.frames.push(Frame::Pay(f));
                        let kind = Kind::Choose { options, reverses: None };
                        self.ask(by, Reason::AssistMana, kind);
                    }
                    Some(Choice::Activate { obj, ability }) => {
                        self.frames.push(Frame::Pay(f));
                        let a = self.mana_ability(by, obj, ability);
                        self.frames.push(Frame::ManaAbility(a));
                    }
                    _ => {
                        f.stage = PayStage::Window;
                        self.frames.push(Frame::Pay(f));
                    }
                }
            }
            // Before the rest is paid. [CR 702.132a]
            PayStage::Assist(by, spent) => {
                let by = *by;
                let generic = f.mana.iter().filter(|n| **n == Need::Any).count();
                let mut pool = self.player(by).mana.clone();
                for m in spent.iter() {
                    pool.remove(pool.iter().position(|x| x == m).expect("it is still there"));
                }
                pool.retain(|m| self.may_spend(m, &f.scope));
                pool.sort_by_key(|m| (m.kind, m.source, m.snow));
                pool.dedup_by(|a, b| (a.kind, a.snow, &a.rider) == (b.kind, b.snow, &b.rider));
                if spent.len() < generic && !pool.is_empty() {
                    let Some(i) = self.take_choice() else {
                        let mut options: Vec<_> = pool.iter().map(spending).collect();
                        options.push(Choice::Done);
                        self.frames.push(Frame::Pay(f));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(by, Reason::Assist, kind);
                    };
                    if i < pool.len() {
                        spent.push(pool.swap_remove(i));
                        return self.frames.push(Frame::Pay(f));
                    }
                }
                let mana = std::mem::take(spent);
                let paid = mana.len();
                without_generic(&mut f.mana, paid);
                let helpers = self.helpers(player, &f.cost, &f.scope);
                if !covers(&f.mana, &self.usable(&self.pool(player), &f.scope), &helpers) {
                    return; // It isn't paid.
                }
                f.stage = f.all_parts();
                if mana.is_empty() {
                    return self.frames.push(Frame::Pay(f));
                }
                f.receipt.spent.extend(mana.iter().cloned());
                f.receipt.helped += paid as u32;
                self.frames.push(Frame::Pay(f));
                self.propose(vec![Event::SpendMana { player: by, mana }]);
            }
            // [CR 118.2]
            PayStage::Window => {
                let payable = |g: &Game| g.can_pay_others(player, &f.others, &f.scope);
                if f.mana.is_empty() {
                    // Nothing to activate mana abilities for. A cost of {0} is paid by
                    // having chosen to cast or activate. [CR 118.5, 118.5a]
                    if payable(self) {
                        f.stage = f.all_parts();
                        self.frames.push(Frame::Pay(f));
                    }
                    return;
                }
                let mut options = self.mana_abilities(player);
                options.push(Choice::Pay);
                let helpers = self.helpers(player, &f.cost, &f.scope);
                let pool = self.pool(player);
                let mut left = f.mana.clone();
                if let Some(by) = f.assisted_by {
                    let help = self.usable(&self.pool(by), &f.scope).len();
                    without_generic(&mut left, help);
                }
                let enough =
                    covers(&left, &self.usable(&pool, &f.scope), &helpers) && payable(self);
                match self.take_choice().map(|i| options[i]) {
                    None => {
                        let reverses = (!enough).then_some(options.len() - 1);
                        self.frames.push(Frame::Pay(f));
                        let kind = Kind::Choose { options, reverses };
                        self.ask(player, Reason::ManaAbilities, kind);
                    }
                    Some(Choice::Activate { obj, ability }) => {
                        self.frames.push(Frame::Pay(f));
                        let a = self.mana_ability(player, obj, ability);
                        self.frames.push(Frame::ManaAbility(a));
                    }
                    Some(_) if enough => {
                        f.stage = match f.assisted_by {
                            Some(by) => PayStage::Assist(by, vec![]),
                            None => f.all_parts(),
                        };
                        self.frames.push(Frame::Pay(f));
                    }
                    Some(_) => {} // Not paid.
                }
            }
            // Each part is an action of its own, for this only. [CR 118.10, 601.2h]
            PayStage::Parts(left) => {
                let mut left = std::mem::take(left);
                if left.is_empty() {
                    self.paid = Some(f.receipt);
                    return;
                }
                // Those that move cards out of a library come last, and those with chance.
                let late = |n: &usize| *n > 0 && f.others[*n - 1].comes_last();
                let early = left.iter().filter(|n| !late(n)).count();
                left.sort_by_key(late);
                let now = if early > 0 { early } else { left.len() };
                let i = match self.take_choice() {
                    Some(i) => i,
                    None if now == 1 || !self.config.ask_payment_order => 0,
                    None => {
                        let options = left[..now].iter().map(|n| Choice::PayPart(*n)).collect();
                        f.stage = PayStage::Parts(left);
                        self.frames.push(Frame::Pay(f));
                        let kind = Kind::Choose { options, reverses: None };
                        return self.ask(player, Reason::PaymentOrder, kind);
                    }
                };
                f.stage = match left.remove(i) {
                    0 => PayStage::Mana { chosen: vec![], left },
                    n => PayStage::Other { part: n - 1, left },
                };
                self.frames.push(Frame::Pay(f));
            }
            PayStage::Discarded(left) => {
                let unseen = |e: &Event| match e {
                    Event::Move(Move { cause: MoveCause::Discard, shown, became, .. }) => {
                        !shown && became.is_some_and(|o| self.obj(o).zone.is_hidden())
                    }
                    _ => false,
                };
                if !self.committed.iter().any(unseen) {
                    f.stage = PayStage::Parts(std::mem::take(left));
                    self.frames.push(Frame::Pay(f));
                } // Otherwise it isn't paid.
            }
            PayStage::Mana { chosen, left: parts } => {
                let Some(&need) = f.mana.get(chosen.len()) else {
                    let coins = std::mem::take(chosen);
                    f.stage = PayStage::Parts(std::mem::take(parts));
                    let events = self.spend_coins(coins, &mut f);
                    self.frames.push(Frame::Pay(f));
                    return self.propose(events);
                };
                // One option for all the mana left that is alike.
                let mut pool = self.player(player).mana.clone();
                let mut helpers = self.helpers(player, &f.cost, &f.scope);
                for c in chosen.iter() {
                    match c {
                        Coin::Mana(m) => {
                            drop(pool.remove(pool.iter().position(|x| x == m).unwrap()))
                        }
                        Coin::Help(h) => helpers.retain(|x| x.obj != h.obj),
                    }
                }
                pool.retain(|m| self.may_spend(m, &f.scope));
                pool.sort_by_key(|m| (m.kind, m.source, m.snow));
                let mut options: Vec<Coin> = vec![];
                for m in pool.iter().filter(|m| need.met_by(m)) {
                    let like = |x: &Coin| matches!(x, Coin::Mana(x) if (x.kind, x.snow, &x.rider) == (m.kind, m.snow, &m.rider));
                    if !options.iter().any(like) {
                        options.push(Coin::Mana(m.clone()));
                    }
                }
                options
                    .extend(helpers.iter().filter(|h| h.pays_for(need)).cloned().map(Coin::Help));
                // Not what the rest of the cost can't do without.
                let rest = &f.mana[chosen.len() + 1..];
                if !helpers.is_empty() || rest.contains(&Need::Snow) {
                    options.retain(|c| {
                        let (mut pool, mut helpers) = (pool.clone(), helpers.clone());
                        match c {
                            Coin::Mana(m) => {
                                drop(pool.remove(pool.iter().position(|x| x == m).unwrap()));
                            }
                            Coin::Help(h) => helpers.retain(|x| x.obj != h.obj),
                        }
                        let pool: Vec<_> = pool.into_iter().map(|m| vec![m]).collect();
                        covers(rest, &pool, &helpers)
                    });
                }
                if let Some(i) = self.take_choice() {
                    chosen.push(options.swap_remove(i));
                    self.frames.push(Frame::Pay(f));
                } else {
                    self.frames.push(Frame::Pay(f));
                    let spend = |c: Coin| match c {
                        Coin::Mana(m) => spending(&m),
                        Coin::Help(h) => Choice::Instead(h.obj),
                    };
                    let options = options.into_iter().map(spend).collect();
                    let kind = Kind::Choose { options, reverses: None };
                    self.ask(player, Reason::SpendMana, kind);
                }
            }
            PayStage::Other { part, left } => {
                let cost = f.others[*part].clone();
                let left = std::mem::take(left);
                if !self.can_pay_one(player, &cost, &f.scope) {
                    return; // An earlier payment used it up.
                }
                let events = match &cost {
                    Cost::Mana(_)
                    | Cost::Waterbend(_)
                    | Cost::ManaCostOf { .. }
                    | Cost::Generic(_)
                    | Cost::Repeat(..)
                    | Cost::Given => {
                        unreachable!("split off")
                    }
                    Cost::Tap => vec![Event::Tap { obj: f.scope.source }],
                    // [CR 107.6]
                    Cost::Untap => vec![Event::Untap { obj: f.scope.source }],
                    // What that means is in `actions.ron`.
                    // One after another. They may be replaced: the cost is paid. [CR 118.11]
                    Cost::Draw(count) => {
                        let scope = Scope { you: player, ..f.scope.clone() };
                        let count = count.clone();
                        let does = [Effect::Draw { who: Ref::You, count, slot: None }].into();
                        f.stage = PayStage::Parts(left);
                        self.frames.push(Frame::Pay(f));
                        self.frames.push(Frame::Run(Box::new(Run::afterwards(scope, does))));
                        return;
                    }
                    Cost::Exert => {
                        let scope = f.scope.clone();
                        f.stage = PayStage::Parts(left);
                        self.frames.push(Frame::Pay(f));
                        let does = [crate::token::act(Act::Exert, Ref::This)].into();
                        self.frames.push(Frame::Run(Box::new(Run::afterwards(scope, does))));
                        return;
                    }
                    // [CR 702.33h]
                    Cost::StickerOnThis => {
                        let scope = Scope { you: player, ..f.scope.clone() };
                        let ticket = Effect::PutCounters {
                            kind: crate::stickers::TICKET.clone(),
                            count: Value::N(1),
                            on: Ref::You,
                            slot: None,
                        };
                        let put = Effect::PutSticker {
                            on: Ref::This,
                            kinds: vec![],
                            optional: true,
                            free: None,
                            slot: None,
                            from: None,
                        };
                        f.stage = PayStage::Parts(left);
                        self.frames.push(Frame::Pay(f));
                        let run = Run::afterwards(scope, [ticket, put].into());
                        self.frames.push(Frame::Run(Box::new(run)));
                        return;
                    }
                    Cost::OneOf(_) | Cost::CollectEvidence(_) | Cost::Forage => {
                        unreachable!("settled when it was announced")
                    }
                    Cost::Mill(v) => {
                        let count = self.count(v, &f.scope) as u32;
                        vec![Event::Mill { player, count }]
                    }
                    // [CR 107.7, 606.4]
                    Cost::Loyalty(v) => {
                        let n = self.value(v, &f.scope, None);
                        let (on, kind) = (Entity::Object(f.scope.source), &LOYALTY);
                        if n > 0 {
                            put_counters(on, kind, n as u32, player).into_iter().collect()
                        } else {
                            take_counters(on, kind, n.unsigned_abs(), player)
                        }
                    }
                    // [CR 107.14]
                    Cost::Energy(v) => {
                        let n = self.count(v, &f.scope) as u32;
                        take_counters(player.into(), &ENERGY, n, player)
                    }
                    Cost::PutCounters { count, .. } | Cost::Blight { count, .. } => {
                        let n = self.count(count, &f.scope) as u32;
                        let (kind, slot) = match &cost {
                            Cost::PutCounters { kind, on, .. } => {
                                (kind.clone(), on.as_ref().and_then(|p| p.slot.clone()))
                            }
                            Cost::Blight { slot, .. } => (CounterKind::new("-1/-1"), slot.clone()),
                            _ => unreachable!("matched above"),
                        };
                        let from = self.can_take_counters(player, &cost, &f.scope);
                        let on = if let [one] = from[..] {
                            Entity::Object(one)
                        } else if let Some(v) = self.take_entities() {
                            v[0]
                        } else {
                            f.stage = PayStage::Other { part: *part, left };
                            self.frames.push(Frame::Pay(f));
                            let from = from.into_iter().map(Entity::Object).collect();
                            let kind = Kind::Select { from, min: 1, max: 1, ordered: false };
                            return self.ask(player, Reason::PayCost, kind);
                        };
                        if let Some(slot) = slot {
                            f.receipt.slots.insert(slot, vec![on]);
                        }
                        let kind = &kind;
                        let mut put = put_counters(on, kind, n, player);
                        if let Some(Event::PutCounters { effect, .. }) = &mut put {
                            *effect = false;
                        }
                        // [CR 701.68d]
                        let did = matches!(cost, Cost::Blight { .. }).then(|| Event::Did {
                            to: None,
                            act: Act::Blight,
                            player,
                            what: on.object().into_iter().collect(),
                            amount: n,
                        });
                        put.into_iter().chain(did).collect()
                    }
                    Cost::RemoveCounters { count, .. } => {
                        let n = self.count(count, &f.scope) as u32;
                        let from = self.removable(player, &cost, &f.scope);
                        let i = match self.take_choice() {
                            Some(i) => i,
                            None if from.len() == 1 || n == 0 => 0,
                            None => {
                                f.stage = PayStage::Other { part: *part, left };
                                self.frames.push(Frame::Pay(f));
                                let choice = |(on, kind)| Choice::Counter { on, kind };
                                let options = from.into_iter().map(choice).collect();
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(player, Reason::PayCost, kind);
                            }
                        };
                        from.get(i).map_or(vec![], |&(o, k)| {
                            let kind = self.obj(o).counters.keys().nth(k).expect("it is there");
                            take_counters(o.into(), kind, n, player)
                        })
                    }
                    // [CR 118.3b, 119.4]
                    Cost::Life(v) => match self.count(v, &f.scope) as u32 {
                        0 => vec![],
                        amount => {
                            vec![Event::LoseLife {
                                player,
                                amount,
                                damage: false,
                                paid: true,
                                radiation: false,
                            }]
                        }
                    },
                    Cost::AddMana(kinds) => {
                        let source = f.scope.source;
                        let mana = kinds.iter().map(|k| self.mana_from(*k, source)).collect();
                        vec![Event::AddMana { player, mana, tapped: None }]
                    }
                    // [CR 702.174a]
                    Cost::ChooseOpponent(slot) => {
                        let from = self.opponents_of(player);
                        // [CR 801.5a]
                        let near = |p: &PlayerId| self.in_range(player, (*p).into());
                        let from: Vec<_> = from.filter(near).collect();
                        let chosen = match (&from[..], self.take_choice()) {
                            ([one], _) => *one,
                            (_, Some(i)) => from[i],
                            _ => {
                                f.stage = PayStage::Other { part: *part, left };
                                self.frames.push(Frame::Pay(f));
                                let options = from.into_iter().map(Choice::Player).collect();
                                let kind = Kind::Choose { options, reverses: None };
                                return self.ask(player, Reason::PayCost, kind);
                            }
                        };
                        f.receipt.slots.insert(slot.clone(), vec![chosen.into()]);
                        vec![]
                    }
                    Cost::GainLife { who, amount } => {
                        let amount = self.count(amount, &f.scope) as u32;
                        let who = self.ref_players(who, &f.scope).into_iter();
                        let gain = |player| Event::GainLife { player, amount, lifelink: None };
                        let gains = who.map(gain);
                        gains.filter(|_| amount > 0).collect()
                    }
                    Cost::Sacrifice(pick)
                    | Cost::Discard(pick)
                    | Cost::Exile(pick)
                    | Cost::PutInGraveyard(pick)
                    | Cost::TapUntapped(pick)
                    | Cost::Return(pick)
                    | Cost::Reveal(pick)
                    | Cost::Behold(pick) => {
                        let n = self.count(&pick.count, &f.scope);
                        let from = self.payment_candidates(player, &cost, pick, &f.scope);
                        let total = pick.total.as_ref();
                        let total = total.map(|(stat, n)| (*stat, self.count(n, &f.scope) as u32));
                        let (n, least) = match pick.count {
                            _ if pick.optional => (n.min(from.len()), 0),
                            Value::OrMore(_) => (n.max(from.len()), n),
                            _ => (n, n),
                        };
                        let chosen = if from.len() == n && total.is_none() && least == n {
                            from
                        } else if pick.random {
                            let mut from = from;
                            self.rng.shuffle(&mut from);
                            from.truncate(n);
                            from
                        } else if let Some(v) = self.take_objects() {
                            v
                        } else {
                            f.stage = PayStage::Other { part: *part, left };
                            self.frames.push(Frame::Pay(f));
                            let worth = total.map(|(stat, _)| self.worth(&from, stat));
                            let from = from.into_iter().map(Entity::Object).collect();
                            let kind = match (total, worth) {
                                (Some((_, total)), Some(worth)) => {
                                    Kind::Gather { from, worth, total }
                                }
                                _ => Kind::Select { from, min: least, max: n, ordered: false },
                            };
                            return self.ask(player, Reason::PayCost, kind);
                        };
                        if let Some(slot) = &pick.slot {
                            let used = chosen.iter().map(|o| Entity::Object(*o));
                            f.receipt.slots.entry(slot.clone()).or_default().extend(used);
                        }
                        let to = |z, cause| {
                            chosen.iter().map(|o| simple_move(*o, z, cause)).collect::<Vec<_>>()
                        };
                        let act = pick.act;
                        let mut events = match cost {
                            Cost::Sacrifice(_) => to(Zone::Graveyard, MoveCause::Sacrifice),
                            Cost::Discard(_) => to(Zone::Graveyard, MoveCause::Discard),
                            Cost::Exile(_) => to(Zone::Exile, MoveCause::Effect),
                            Cost::PutInGraveyard(_) => to(Zone::Graveyard, MoveCause::Effect),
                            Cost::Return(_) => to(Zone::Hand, MoveCause::Effect),
                            // One already revealed can be again. [CR 701.20c]
                            Cost::Behold(_) | Cost::Reveal(_) => {
                                let mut cards = chosen.clone();
                                cards.retain(|o| self.obj(*o).zone == Zone::Hand);
                                let reveal = Event::Reveal { cards, to: PlayerSet::ALL };
                                let any = chosen.iter().any(|o| self.obj(*o).zone == Zone::Hand);
                                any.then_some(reveal).into_iter().collect()
                            }
                            _ => chosen.iter().map(|obj| Event::Tap { obj: *obj }).collect(),
                        };
                        let source = f.scope.source;
                        let did = |act| Event::Did {
                            to: matches!(act, Act::Crew | Act::Saddle | Act::Enlist)
                                .then_some(source),
                            act,
                            player,
                            what: chosen.clone(),
                            amount: n as u32,
                        };
                        events.extend(act.map(did));
                        events
                    }
                };
                f.stage = match &cost {
                    Cost::Discard(pick) if pick.what.iter().any(is_characteristic) => {
                        PayStage::Discarded(left)
                    }
                    _ => PayStage::Parts(left),
                };
                self.frames.push(Frame::Pay(f));
                if !events.is_empty() {
                    self.propose(events);
                }
            }
        }
    }

    fn payment_candidates(&self, p: PlayerId, cost: &Cost, pick: &Pick, s: &Scope) -> Vec<ObjId> {
        // While a card is being cast, it is no longer in the hand.
        let gone = self.obj(s.source).zone == Zone::Hand && !pick.what.contains(&Filter::This);
        // [CR 702.122d, 702.196b]
        let cants = pick.act.map(|_| self.cants()).unwrap_or_default();
        let barred = |o: ObjId| {
            cants.iter().any(|(s, c)| {
                matches!(c, Cant::BeUsedFor { what, act } if pick.act == Some(*act)
                    && self.has_qualities(o.into(), what, s))
            })
        };
        let ok = |o: &ObjId| {
            !barred(*o)
                && !(gone && *o == s.source)
                && self.has_qualities(Entity::Object(*o), &pick.what, s)
                && !self.is_moving(*o)
        };
        match cost {
            // "Reveal this card from your hand or from the command zone". [CR 702.49d]
            Cost::Reveal(_) if self.obj(s.source).zone == Zone::Command => {
                Some(s.source).into_iter().filter(ok).collect()
            }
            Cost::Discard(_) | Cost::Reveal(_) => {
                self.player(p).hand.iter().copied().filter(ok).collect()
            }
            // [CR 701.4a]
            Cost::Behold(_) => {
                let hand = self.player(p).hand.iter().copied();
                hand.chain(self.controlled_by(p)).filter(ok).collect()
            }
            // [CR 701.21a]
            Cost::Sacrifice(_) => self.controlled_by(p).filter(ok).collect(),
            Cost::TapUntapped(_) => {
                let mine = self.controlled_by(p).filter(|o| !self.obj(*o).tapped && ok(o));
                mine.collect()
            }
            _ => {
                let v = self.find(&pick.what, s).into_iter().filter_map(Entity::object);
                v.filter(ok).collect()
            }
        }
    }

    /// What each of these counts for a total. Never less than nothing. [CR 107.1b]
    fn worth(&self, of: &[ObjId], stat: Stat) -> Vec<u32> {
        let worth = |o: &ObjId| {
            let c = self.chars(*o);
            match stat {
                Stat::Power => c.power.unwrap_or(0).max(0) as u32,
                Stat::Toughness => c.toughness.unwrap_or(0).max(0) as u32,
                Stat::ManaValue => self.mana_value(*o).max(0) as u32,
                Stat::Life => 0,
            }
        };
        of.iter().map(worth).collect()
    }

    /// What a player can put the counters of a cost on.
    fn can_take_counters(&self, p: PlayerId, cost: &Cost, s: &Scope) -> Vec<ObjId> {
        let creature = [Filter::Type(CardType::Creature)];
        let (kind, count, on) = match cost {
            Cost::PutCounters { kind, count, on } => {
                (kind.clone(), count, on.as_ref().map(|p| &p.what[..]))
            }
            Cost::Blight { count, .. } => (CounterKind::new("-1/-1"), count, Some(&creature[..])),
            _ => return vec![],
        };
        let n = self.count(count, s) as u32;
        let can = |o: &ObjId| {
            let mut put = put_counters((*o).into(), &kind, n, p).into_iter();
            !put.any(|e| self.cant_happen(&e))
        };
        match on {
            Some(what) => {
                let like = |o: &ObjId| self.has_qualities((*o).into(), what, s);
                self.controlled_by(p).filter(like).filter(can).collect()
            }
            None => {
                let there =
                    |o: &ObjId| self.present(*o).is_some_and(|o| o.zone == Zone::Battlefield);
                Some(s.source).filter(there).filter(can).into_iter().collect()
            }
        }
    }

    /// Counters that can be removed to pay a cost: the permanent and the position of
    /// the kind.
    fn removable(&self, p: PlayerId, cost: &Cost, s: &Scope) -> Vec<(ObjId, usize)> {
        let Cost::RemoveCounters { kinds, count, from } = cost else { return vec![] };
        let n = self.count(count, s) as u32;
        let from = self.controlled_by(p).filter(|o| self.has_qualities((*o).into(), from, s));
        let on = |o: ObjId| {
            let all = self.obj(o).counters.iter().enumerate();
            let fits =
                all.filter(|(_, (k, has))| **has >= n && (kinds.is_empty() || kinds.contains(k)));
            fits.map(move |(i, _)| (o, i)).collect::<Vec<_>>()
        };
        from.flat_map(on).collect()
    }

    /// Not summoning sick, if it is a creature. [CR 302.6, 602.5a]
    fn may_tap_or_untap(&self, id: ObjId) -> bool {
        !self.chars(id).is(CardType::Creature) || !self.is_summoning_sick(id)
    }

    fn can_pay_one(&self, p: PlayerId, cost: &Cost, s: &Scope) -> bool {
        let source = || self.present(s.source).filter(|o| o.zone == Zone::Battlefield);
        // [CR 614.17b]
        let stopped = |kind: &CounterKind, n: u32| {
            let mut put = put_counters(s.source.into(), kind, n, p).into_iter();
            put.any(|e| self.cant_happen(&e))
        };
        match cost {
            Cost::Mana(_) | Cost::Waterbend(_) => true,
            Cost::AddMana(_) => true,
            Cost::ChooseOpponent(_) => self.opponents_of(p).any(|o| self.in_range(p, o.into())),
            // [CR 121.3]
            Cost::Draw(n) => {
                let n = self.count(n, s) as u32;
                n <= self.draws_left(p)
            }
            Cost::ManaCostOf { .. } | Cost::Generic(_) | Cost::Repeat(..) | Cost::Given => false, // It should have been made concrete.
            // [CR 107.5, 107.6, 118.3]
            Cost::Tap => source().is_some_and(|o| !o.tapped && self.may_tap_or_untap(o.id)),
            Cost::Untap => source().is_some_and(|o| o.tapped && self.may_tap_or_untap(o.id)),
            // [CR 606.6]
            Cost::Loyalty(v) => source().is_some_and(|o| {
                let has = self.counters_on(o.id.into(), &LOYALTY) as i32;
                let n = self.value(v, s, None);
                has + n.min(0) >= 0 && (n <= 0 || !stopped(&LOYALTY, n as u32))
            }),
            Cost::Energy(v) => self.counters_on(p.into(), &ENERGY) as usize >= self.count(v, s),
            // [CR 701.17b]
            Cost::Mill(v) => self.player(p).library.len() >= self.count(v, s),
            // [CR 701.68b]
            Cost::PutCounters { .. } | Cost::Blight { .. } => {
                !self.can_take_counters(p, cost, s).is_empty()
            }
            // [CR 701.43b, 701.43c]
            Cost::Exert => source().is_some(),
            Cost::StickerOnThis => true,
            Cost::OneOf(v) => v.iter().any(|c| self.can_pay_others(p, c, s)),
            // [CR 701.59b]
            Cost::CollectEvidence(_) | Cost::Forage => {
                self.can_pay_one(p, &cost.meaning().expect("it has one"), s)
            }
            Cost::RemoveCounters { count, .. } => {
                self.count(count, s) == 0 || !self.removable(p, cost, s).is_empty()
            }
            Cost::Life(v) => {
                // [CR 119.4, 119.4b, 119.8]
                let n = self.value(v, s, None);
                // [CR 903.4f]
                let undefined = *v == Value::CommanderColors && self.identity(p).is_none();
                // What a teammate has paid is gone from the total that they share. [CR 810.9b]
                !undefined && (n <= 0 || self.player(p).life >= n && !self.cant_lose_life(p))
            }
            // [CR 119.7]
            Cost::GainLife { who, amount } => {
                let mut who = self.ref_players(who, s).into_iter();
                self.count(amount, s) == 0 || who.all(|p| !self.cant_gain_life(p))
            }
            Cost::Sacrifice(pick)
            | Cost::Discard(pick)
            | Cost::Exile(pick)
            | Cost::PutInGraveyard(pick)
            | Cost::TapUntapped(pick)
            | Cost::Return(pick)
            | Cost::Reveal(pick)
            | Cost::Behold(pick) => {
                let from = self.payment_candidates(p, cost, pick, s);
                let enough = |(stat, n): &(Stat, Value)| {
                    let worth = self.worth(&from, *stat).into_iter().map(|w| w as usize);
                    worth.sum::<usize>() >= self.count(n, s)
                };
                (pick.optional || from.len() >= self.count(&pick.count, s))
                    && pick.total.as_ref().is_none_or(enough)
            }
        }
    }
    fn can_pay_others(&self, p: PlayerId, costs: &[Cost], s: &Scope) -> bool {
        costs.iter().all(|c| self.can_pay_one(p, c, s)) && self.can_pay_together(p, costs, s)
    }
    /// Whether there is enough for all parts at once: life, energy, and a different
    /// object for each one that has to be sacrificed, discarded or exiled, or tapped.
    /// [CR 118.3]
    fn can_pay_together(&self, p: PlayerId, costs: &[Cost], s: &Scope) -> bool {
        let (mut life, mut energy) = (0, 0);
        let (mut used_up, mut tapped) = (vec![], vec![]);
        for c in costs {
            match c {
                Cost::Life(v) => life += self.count(v, s) as i32,
                Cost::Energy(v) => energy += self.count(v, s),
                Cost::Tap => tapped.push(vec![s.source]),
                Cost::Sacrifice(pick)
                | Cost::Discard(pick)
                | Cost::Exile(pick)
                | Cost::PutInGraveyard(pick)
                | Cost::Return(pick)
                | Cost::TapUntapped(pick) => {
                    let n = if pick.optional { 0 } else { self.count(&pick.count, s) };
                    let from = self.payment_candidates(p, c, pick, s);
                    let taps = matches!(c, Cost::TapUntapped(_));
                    let to = if taps { &mut tapped } else { &mut used_up };
                    to.extend(vec![from; n]);
                }
                _ => {}
            }
        }
        (life == 0 || life <= self.player(p).life)
            && energy <= self.counters_on(p.into(), &ENERGY) as usize
            && all_different(&used_up)
            && all_different(&tapped)
    }

    /// Whether the player could pay with what they have and the mana they can make.
    /// Used to decide what to offer, so it must never wrongly say no.
    pub(crate) fn could_pay(&self, p: PlayerId, cost: &[Cost], s: &Scope) -> bool {
        let changers = self.cost_changers();
        let free = changers.costs.is_empty() && !cost.iter().any(has_mana);
        let means = if free && s.paying != Paying::Cast {
            Means { abilities: vec![], sources: Sources::Exact(vec![]), changers }
        } else {
            self.means(p)
        };
        self.could_pay_with(p, cost, s, &means)
    }
    pub(crate) fn could_pay_with(
        &self,
        p: PlayerId,
        cost: &[Cost],
        s: &Scope,
        means: &Means,
    ) -> bool {
        if cost.iter().any(|c| c.meaning().is_some()) {
            let mut cost = cost.to_vec();
            unfold(&mut cost);
            return self.could_pay_with(p, &cost, s, means);
        }
        if let Some(i) = cost.iter().position(is_early) {
            return self.early_candidates(p, cost, i, s).into_iter().any(|o| {
                let (cost, s) = chosen_early(cost, i, o, s);
                self.could_pay_with(p, &cost, &s, means)
            });
        }
        // Try every way to pay for symbols that have several.
        if let Some((c, i, ways)) = open_part(cost) {
            return ways.into_iter().any(|way| {
                let mut cost = cost.to_vec();
                settle(&mut cost, c, i, way);
                self.could_pay_with(p, &cost, s, means)
            });
        }
        let more = match s.paying {
            Paying::Else => vec![],
            _ => self.increases(&means.changers.costs, s, true),
        };
        every_way(more).iter().any(|more| self.could_pay_total(p, cost, more, s, means))
    }
    /// The same when it is settled how each symbol is paid for.
    fn could_pay_total(
        &self,
        p: PlayerId,
        cost: &[Cost],
        more: &[Cost],
        s: &Scope,
        means: &Means,
    ) -> bool {
        let (mut mana, others) = self.total_cost(cost, more, &means.changers, s);
        without_generic(&mut mana, self.help_in_sight(p, s));
        self.can_pay_others(p, &others, s)
            && (mana.is_empty() || {
                let helpers = self.helpers(p, cost, s);
                match &means.sources {
                    Sources::Exact(v) => covers(&mana, &self.usable(v, s), &helpers),
                    Sources::AtMost(n) => mana.len() <= n.saturating_add(helpers.len()),
                }
            })
    }

    fn has_assist(&self, s: &Scope) -> bool {
        s.paying == Paying::Cast && self.chars(s.source).with(Keyword::Assist)
    }
    /// How much of the generic mana in the cost of a spell with assist another player could pay
    /// for, as far as everybody can see. [CR 702.132a]
    fn help_in_sight(&self, p: PlayerId, s: &Scope) -> usize {
        if !self.has_assist(s) {
            return 0;
        }
        let others = self.apnap().filter(|q| *q != p);
        let most = others.map(|q| match self.means_among(q, true).sources {
            Sources::Exact(v) => self.usable(&v, s).len(),
            Sources::AtMost(n) => n,
        });
        most.max().unwrap_or(0)
    }

    /// What can be tapped or exiled to help pay for this.
    /// [CR 701.67a, 702.51a, 702.66a, 702.126a]
    fn helpers(&self, p: PlayerId, cost: &[Cost], s: &Scope) -> Vec<Helper> {
        let mut out: Vec<Helper> = vec![];
        let mut add = |h: Helper| match out.iter_mut().find(|x| x.obj == h.obj) {
            Some(x) => {
                x.any |= h.any;
                x.water |= h.water;
                x.colors.extend(h.colors);
                x.slot = x.slot.take().or(h.slot);
            }
            None => out.push(h),
        };
        // It will be tapped anyway.
        let taps = |o: ObjId| o == s.source && cost.contains(&Cost::Tap);
        let ready = |o: &ObjId| !self.obj(*o).tapped && !taps(*o);
        let blank = |obj| Helper {
            obj,
            exile: false,
            any: false,
            colors: vec![],
            water: false,
            slot: None,
        };
        if cost.iter().any(|c| matches!(c, Cost::Waterbend(_))) {
            for &obj in self.battlefield.iter().filter(|o| ready(o)) {
                let c = self.chars(obj);
                if self.obj(obj).controller == Some(p)
                    && (c.is(CardType::Artifact) || c.is(CardType::Creature))
                {
                    add(Helper { water: true, ..blank(obj) });
                }
            }
        }
        if s.paying != Paying::Cast {
            return out;
        }
        for a in &self.chars(s.source).abilities {
            let Ability::PayInstead { exile, what, colored, slot } = a else { continue };
            for obj in self.find(what, s).into_iter().filter_map(Entity::object) {
                if obj != s.source && (*exile || ready(&obj)) {
                    let colors = self.chars(obj).colors.iter().filter(|_| *colored);
                    let colors = colors.collect();
                    let (exile, slot) = (*exile, slot.clone());
                    add(Helper { any: true, colors, exile, slot, ..blank(obj) });
                }
            }
        }
        out
    }

    /// All of a mana cost is paid at the same time, whatever it is paid with.
    fn spend_coins(&self, coins: Vec<Coin>, f: &mut Pay) -> Vec<Event> {
        let player = f.player;
        let (mut mana, mut events) = (vec![], vec![]);
        for c in coins {
            match c {
                Coin::Mana(m) => mana.push(m),
                Coin::Help(h) => {
                    events.push(if h.exile {
                        simple_move(h.obj, Zone::Exile, MoveCause::Effect)
                    } else {
                        Event::Tap { obj: h.obj }
                    });
                    if let Some(slot) = h.slot {
                        f.receipt.slots.entry(slot).or_default().push(h.obj.into());
                    }
                }
            }
        }
        if !mana.is_empty() {
            f.receipt.spent.extend(mana.iter().cloned());
            events.insert(0, Event::SpendMana { player, mana });
        }
        // Whichever way it was paid. [CR 701.67c]
        let times = f.cost.iter().filter(|c| matches!(c, Cost::Waterbend(_))).count();
        let did = Event::Did { act: Act::Waterbend, player, what: vec![], amount: 1, to: None };
        events.extend(std::iter::repeat_n(did, times));
        events
    }

    /// The mana a player has, in the form of sources.
    fn pool(&self, p: PlayerId) -> Vec<Vec<Mana>> {
        self.player(p).mana.iter().map(|m| vec![m.clone()]).collect()
    }
    /// Without the mana that can't be spent on this. [CR 106.6]
    fn usable<'a>(&self, sources: &'a [Vec<Mana>], s: &Scope) -> Cow<'a, [Vec<Mana>]> {
        if sources.iter().flatten().all(|m| m.rider.is_none()) {
            return sources.into();
        }
        let able = |v: &Vec<Mana>| -> Vec<Mana> {
            v.iter().filter(|m| self.may_spend(m, s)).cloned().collect()
        };
        sources.iter().map(able).filter(|v| !v.is_empty()).collect()
    }

    /// The mana there is and could be made, and with which abilities.
    pub(crate) fn means(&self, p: PlayerId) -> Means {
        self.means_among(p, false)
    }
    /// Perhaps only with what everybody can see.
    fn means_among(&self, p: PlayerId, in_sight: bool) -> Means {
        // Mana added by triggered abilities each time a permanent is tapped for mana.
        let on_field = self.battlefield.iter().filter(|o| self.has_kind(**o, Has::Triggered));
        let on_field = on_field.flat_map(|o| self.chars(*o).triggered());
        let extra: usize = on_field
            .map(|(_, a)| a)
            .chain(self.delayed.iter().map(|d| &d.ability))
            .filter(|a| a.is_mana_ability())
            .map(|a| a.body.mana_added().unwrap_or(MANY))
            .fold(0, usize::saturating_add);
        // Or because of replacement effects. [CR 106.12b]
        let extra = if self.may_change_mana() { MANY } else { extra };
        let mut makers = vec![];
        let cants = self.cants();
        let changers = self.cost_changers();
        let cheaper = changers.costs.iter().any(|(_, _, c)| matches!(c.by, Adjust::Less { .. }));
        let mut known = Producers::new();
        for obj in self.usable_by(p).filter(|o| !in_sight || !self.obj(*o).zone.is_hidden()) {
            for (i, a) in self.chars(obj).activated() {
                let this = (obj, i as u32);
                // Not again before it has resolved. [CR 605.3c]
                let busy = |f: &Frame| matches!(f, Frame::ManaAbility(m) if (m.obj, m.which) == (this.0, self.chars(this.0).ability_id(this.1 as usize)));
                let scope =
                    Scope::new(obj, p).paying(Paying::activating(a, self.chars(obj), Some(i)));
                // Everything but the mana has to be payable already.
                let rest = |c: &Cost| self.can_pay_one(p, c, &scope);
                if a.is_mana_ability()
                    && !a.as_instant
                    && !self.frames.iter().any(busy)
                    && self.may_use(&scope, i, a)
                    && !self.is_forbidden(&cants, &scope, true)
                    && a.cost.iter().all(rest)
                {
                    makers.push(Maker {
                        this,
                        ability: a,
                        scope,
                        exact: (extra == 0 && a.cost == [Cost::Tap])
                            .then(|| self.mana_made(obj, p, a, &mut known))
                            .flatten(),
                        most: most_made(a, extra, cheaper),
                    });
                }
            }
        }
        // The mana for one may come from others: add those that can be paid for with
        // the ones found so far, until there are no more.
        let mut found = vec![false; makers.len()];
        loop {
            let these = makers.iter().zip(&found).filter(|(_, f)| **f).map(|(m, _)| m);
            let choice = |m: &Maker| Choice::Activate { obj: m.this.0, ability: m.this.1 };
            let means = Means {
                abilities: these.clone().map(choice).collect(),
                sources: self.sources(p, these),
                changers: changers.clone(),
            };
            let mut more = false;
            for (m, found) in makers.iter().zip(&mut found).filter(|(_, f)| !**f) {
                *found = self.could_pay_with(p, &m.ability.cost, &m.scope, &means);
                more |= *found;
            }
            if !more {
                return means;
            }
        }
    }

    /// Whether the loyalty abilities of this haven't been used up this turn, by whomever.
    /// [CR 606.3]
    fn may_use_loyalty(&self, p: PlayerId, obj: ObjId) -> bool {
        match self.times_used(obj, ANY_LOYALTY) {
            0 => true,
            1 => self.working(&[Has::LoyaltyTwice]).any(|w| {
                matches!(w.ability, Ability::LoyaltyTwice(what)
                    if w.you == p && self.has_qualities(obj.into(), what, &w.scope()))
            }),
            _ => false,
        }
    }

    /// What each mana an ability makes can be, if that is certain.
    fn mana_made(
        &self,
        obj: ObjId,
        p: PlayerId,
        a: &Activated,
        known: &mut Producers,
    ) -> Option<Vec<Vec<Mana>>> {
        match &a.body.effects[..] {
            [Effect::AddMana(v)] => Some(v.iter().map(|k| vec![self.mana_from(*k, obj)]).collect()),
            [Effect::AddManaOf { who: Ref::You, choices, count: Value::N(n), only, .. }] => {
                let only = self.settled_spending(only, &Scope::new(obj, p));
                let rider = Rider { controller: p, only: only.clone(), when_spent: None };
                let rider = (!only.is_empty()).then(|| Arc::new(rider));
                let one = |k| Mana { rider: rider.clone(), ..self.mana_from(k, obj) };
                let choices = self.palette_with(choices, &Scope::new(obj, p), known);
                let any: Vec<Mana> = choices.into_iter().map(one).collect();
                Some(if any.is_empty() { vec![] } else { vec![any; *n as usize] })
            }
            _ => None,
        }
    }

    /// The mana there is or can be made with these.
    fn sources<'a>(
        &self,
        p: PlayerId,
        with: impl Iterator<Item = &'a Maker<'a>> + Clone,
    ) -> Sources {
        let mut all = self.pool(p);
        if with.clone().any(|m| m.exact.is_none()) {
            return Sources::AtMost(with.map(|m| m.most).fold(all.len(), usize::saturating_add));
        }
        // Abilities of one permanent that all need {T} are alternatives. This allows
        // for mixing them, which matters only if they make several mana.
        let mut by_permanent: BTreeMap<ObjId, Vec<&Vec<Vec<Mana>>>> = BTreeMap::new();
        for m in with {
            by_permanent.entry(m.this.0).or_default().extend(&m.exact);
        }
        for each in by_permanent.into_values() {
            if let [one] = each[..] {
                all.extend(one.iter().cloned());
            } else {
                let most = each.iter().map(|v| v.len()).max().unwrap_or(0);
                let any: Vec<Mana> = each.into_iter().flatten().flatten().cloned().collect();
                all.extend(vec![any; most]);
            }
        }
        Sources::Exact(all)
    }

    /// While mana abilities can be activated to pay for something, a good choice of what to do next:
    /// it leaves creatures untapped if it can, and then what makes the most types of mana. `None`
    /// if nothing is being paid, or if this can't tell. It only uses what the player who pays can
    /// see. [CR 601.2g, 602.2b]
    pub fn payment_advice(&self) -> Option<Choice> {
        let Some(Frame::Pay(f)) = self.frames.last() else { return None };
        if !matches!(f.stage, PayStage::Window) {
            return None;
        }
        let p = f.player;
        // What each ability of a permanent makes, for the permanents that matter least first.
        let mut makers: Vec<(ObjId, Ways)> = vec![];
        for c in self.mana_abilities(p) {
            let Choice::Activate { obj, ability } = c else { continue };
            let chars = self.chars(obj);
            let (_, a) = chars.activated().find(|(i, _)| *i == ability as usize)?;
            let made = self.mana_made(obj, p, a, &mut Producers::new());
            let Some(made) = made.filter(|_| a.cost == [Cost::Tap]) else { continue };
            let made = self.usable(&made, &f.scope).into_owned();
            match makers.iter_mut().find(|m| m.0 == obj) {
                Some(m) => m.1.push((c, made)),
                None => makers.push((obj, vec![(c, made)])),
            }
        }
        makers.sort_by_cached_key(|(obj, ways)| {
            let mut kinds: Vec<_> =
                ways.iter().flat_map(|w| w.1.iter().flatten()).map(|m| m.kind).collect();
            kinds.sort();
            kinds.dedup();
            (self.chars(*obj).is(CardType::Creature), kinds.len())
        });
        let helpers = self.helpers(p, &f.cost, &f.scope);
        let pool = self.usable(&self.pool(p), &f.scope).into_owned();
        // Any one of the abilities of a permanent can be used.
        let any = |ways: &Ways| {
            let most = ways.iter().map(|w| w.1.len()).max().unwrap_or(0);
            vec![ways.iter().flat_map(|w| w.1.iter().flatten().cloned()).collect::<Vec<_>>(); most]
        };
        let enough = |now: &[Vec<Mana>], rest: &[(ObjId, Ways)]| {
            let all = pool.iter().chain(now).cloned();
            let all: Vec<_> = all.chain(rest.iter().flat_map(|m| any(&m.1))).collect();
            covers(&f.mana, &all, &helpers)
        };
        if !enough(&[], &makers) {
            return None;
        }
        // Do without as many as possible, beginning with those that matter most.
        for i in (0..makers.len()).rev() {
            let one = makers.remove(i);
            if !enough(&[], &makers) {
                makers.insert(i, one);
            }
        }
        if makers.is_empty() {
            return Some(Choice::Pay);
        }
        let (_, ways) = makers.remove(0);
        ways.iter().find(|w| enough(&w.1, &makers)).map(|w| w.0)
    }
    /// Whether what is being paid for at this moment can still be paid for, if mana abilities can be
    /// activated for it. [CR 601.2g]
    pub fn payment_in_sight(&self) -> bool {
        self.payment_advice().is_some()
    }

    /// "When that mana is spent". Each mana triggers by itself. [CR 106.6]
    fn trigger_on_spending(&mut self, spent: &[Mana], s: &Scope) {
        for m in spent {
            let Some(rider) = &m.rider else { continue };
            let Some(when) = &rider.when_spent else { continue };
            if self.is_spent_on(&when.on, m, s) {
                // [CR 106.6]
                if when.at_once {
                    let cause = Cause { objects: vec![s.source], ..Cause::default() };
                    let scope = Scope { cause, ..Scope::new(m.source, rider.controller) };
                    let run = Run::unstacked(scope, when.body.clone());
                    self.frames.push(Frame::Run(Box::new(run)));
                    continue;
                }
                let ability = StackAbility::new(m.source, when.body.clone(), None, None);
                let cause = Cause { objects: vec![s.source], ..Cause::default() };
                let id = self.new_id();
                let now = Pending { id, ..Pending::new(rider.controller, ability, cause) };
                self.triggered.push(now);
            }
        }
    }

    // ---- Mana abilities ----

    /// Mana abilities `p` can activate now. [CR 605.3a]
    pub(crate) fn mana_abilities(&self, p: PlayerId) -> Vec<Choice> {
        self.means(p).abilities
    }

    // [CR 605.3b, 405.6c]
    pub(crate) fn step_mana_ability(&mut self, mut f: ManaAbility) {
        let scope = Scope::new(f.obj, f.player).given(f.which).paying(Paying::MANA);
        // The ability exists independently of its source. [CR 113.7a]
        let a = f.ability.clone();
        if !f.paying {
            f.paying = true;
            if a.cost.len() > 1 || !self.cost_changers().costs.is_empty() {
                f.before = Some(self.snapshot());
            }
            let player = f.player;
            let begins = self.begins_to_activate(player, f.obj, f.which);
            self.frames.push(Frame::ManaAbility(f));
            self.pay(player, &a.cost, scope);
            if !begins.is_empty() {
                self.propose(begins); // Happens first.
            }
            return;
        }
        if let Some(receipt) = self.paid.take() {
            self.trigger_on_spending(&receipt.spent, &scope);
            let scope = Scope { slots: receipt.slots, ..scope };
            let run = Run::unstacked(scope, a.body.clone());
            let run = run.activated(f.serial, a.cost.contains(&Cost::Tap));
            self.frames.push(Frame::Run(Box::new(run)));
            if self.present(f.obj).is_some() && (a.per_turn.is_some() || a.once) {
                let (obj, ability, once) = (f.obj, f.which, a.once);
                self.propose(vec![Event::Used { obj, ability, once, done: None }]);
            }
        } else if let Some(before) = f.before {
            self.go_back_to(before);
        }
    }
}

impl Pay {
    fn all_parts(&self) -> PayStage {
        // Even {0} is paid. [CR 701.67c]
        let water = self.cost.iter().any(|c| matches!(c, Cost::Waterbend(_)));
        let first = if self.mana.is_empty() && !water { 1 } else { 0 };
        PayStage::Parts((first..=self.others.len()).collect())
    }
}

/// The most mana an ability could add, after what it takes. `extra` more is made
/// whenever something is tapped for mana. It might take less if it is `cheaper`.
fn most_made(a: &Activated, extra: usize, cheaper: bool) -> usize {
    let (needs, _) = split_cost(&settled_cheaply(&a.cost), 0);
    let needs = if cheaper { 0 } else { needs.len() };
    let taps = a.cost.contains(&Cost::Tap);
    let made = a.body.mana_added().unwrap_or(MANY);
    let made = made.saturating_add(if taps { extra } else { 0 });
    let goes = |c: &Cost| match c {
        Cost::Sacrifice(p) | Cost::Exile(p) | Cost::Discard(p) => p.what.contains(&Filter::This),
        _ => false,
    };
    let times =
        if taps || a.cost.iter().any(goes) { 1 } else { a.per_turn.map_or(MANY, |n| n as usize) };
    made.saturating_sub(needs).saturating_mul(times)
}

/// Whether each can have an object of its own from among those that would do.
fn all_different(each: &[Vec<ObjId>]) -> bool {
    /// Find one for `i`, making others change theirs if necessary.
    fn place(
        i: usize,
        each: &[Vec<ObjId>],
        tried: &mut Vec<ObjId>,
        has: &mut BTreeMap<ObjId, usize>,
    ) -> bool {
        each[i].iter().any(|o| {
            if tried.contains(o) {
                return false;
            }
            tried.push(*o);
            let free = match has.get(o).copied() {
                None => true,
                Some(other) => place(other, each, tried, has),
            };
            if free {
                has.insert(*o, i);
            }
            free
        })
    }
    let mut has = BTreeMap::new();
    each.len() < 2 || (0..each.len()).all(|i| place(i, each, &mut vec![], &mut has))
}

fn take_counters(from: Entity, kind: &CounterKind, count: u32, by: PlayerId) -> Vec<Event> {
    let e = Event::RemoveCounters { from, kind: kind.clone(), count, by: Some(by) };
    if count > 0 { vec![e] } else { vec![] }
}

/// Pairs of mana abilities, where mana from the first was spent on the second.
/// `pool` is the mana from before.
fn mana_spent_on(journal: &[Entry], p: PlayerId, pool: &[Mana]) -> Vec<(u64, u64)> {
    let mut pool: Vec<_> = pool.iter().map(|m| (m, None)).collect();
    let mut out = vec![];
    for e in journal {
        for event in &e.events {
            match event {
                Event::AddMana { player, mana, .. } if *player == p => {
                    pool.extend(mana.iter().map(|m| (m, Some(e.serial))));
                }
                Event::SpendMana { player, mana } if *player == p => {
                    for m in mana {
                        let i = pool.iter().position(|x| x.0 == m).expect("mana is in the pool");
                        out.extend(pool.remove(i).1.map(|from| (from, e.serial)));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The cost once somebody has paid for this much of its generic mana. [CR 702.132a]
fn without_generic(mana: &mut Vec<Need>, mut paid: usize) {
    mana.retain(|n| {
        let this = *n == Need::Any && paid > 0;
        paid -= usize::from(this);
        !this
    });
}
fn spending(m: &Mana) -> Choice {
    Choice::Spend { kind: m.kind, source: m.source, snow: m.snow, special: m.rider.is_some() }
}

fn part(body: Arc<Body>) -> Part {
    Part { body, targets: vec![], divided: vec![], lost: vec![] }
}

/// Whether X has to be chosen for it. [CR 107.3a]
pub(crate) fn uses_x(c: &Cost) -> bool {
    fn x(v: &Value) -> bool {
        match v {
            Value::X => true,
            Value::Times(_, v) | Value::Half { of: v, .. } => x(v),
            Value::Product(all) => all.iter().any(x),
            Value::Sum(v) => v.iter().any(x),
            _ => false,
        }
    }
    match c {
        Cost::Mana(m) | Cost::Waterbend(m) => m.0.contains(&ManaSymbol::X),
        Cost::ManaCostOf { .. } | Cost::Generic(_) | Cost::AddMana(_) | Cost::Given => false,
        Cost::Repeat(n, all) => x(n) || all.iter().any(uses_x),
        Cost::Life(v) | Cost::Energy(v) | Cost::Loyalty(v) | Cost::Mill(v) | Cost::Draw(v) => x(v),
        Cost::OneOf(v) => v.iter().flatten().any(uses_x),
        Cost::CollectEvidence(v) => x(v),
        Cost::Blight { count, .. } => x(count),
        Cost::PutCounters { count, .. }
        | Cost::RemoveCounters { count, .. }
        | Cost::GainLife { amount: count, .. } => x(count),
        Cost::Sacrifice(p)
        | Cost::Discard(p)
        | Cost::Exile(p)
        | Cost::PutInGraveyard(p)
        | Cost::TapUntapped(p)
        | Cost::Return(p)
        | Cost::Reveal(p)
        | Cost::Behold(p) => x(&p.count),
        Cost::Tap
        | Cost::Untap
        | Cost::Exert
        | Cost::StickerOnThis
        | Cost::Forage
        | Cost::ChooseOpponent(_) => false,
    }
}

/// The ways to pay for a symbol, if there are several. [CR 107.4e, 107.4f]
pub(crate) fn ways(s: ManaSymbol) -> Vec<Choice> {
    let mana = |c: Color| Choice::PayMana(c.into());
    match s {
        ManaSymbol::Hybrid(a, b) => vec![mana(a), mana(b)],
        ManaSymbol::MonoHybrid(n, c) => vec![mana(c), Choice::PayGeneric(n)],
        ManaSymbol::ColorlessHybrid(c) => vec![Choice::PayMana(ManaType::Colorless), mana(c)],
        ManaSymbol::Phyrexian(c) => vec![mana(c), Choice::PayLife],
        ManaSymbol::HybridPhyrexian(a, b) => vec![mana(a), mana(b), Choice::PayLife],
        _ => vec![],
    }
}

/// Say what costs that are keyword actions consist of.
fn unfold(cost: &mut [Cost]) {
    for c in cost {
        if let Some(m) = c.meaning() {
            *c = m;
        }
    }
}

/// Whether what it is paid with is chosen before anything is paid.
fn is_early(c: &Cost) -> bool {
    c.pick().is_some_and(|p| p.early)
}
/// The cost, and the scope for paying it, once `with` is chosen for its `i`th part.
fn chosen_early(cost: &[Cost], i: usize, with: Option<ObjId>, s: &Scope) -> (Vec<Cost>, Scope) {
    let (mut cost, mut s) = (cost.to_vec(), s.clone());
    let pick = cost[i].pick_mut().expect("it is early");
    let slot = pick.slot.clone().unwrap_or_else(|| "early".into());
    (pick.early, pick.optional) = (false, false);
    pick.count = Value::N(with.is_some().into());
    pick.what = vec![Filter::Among(Ref::PaidWith(slot.clone()))];
    s.slots.insert(slot, with.map(Entity::Object).into_iter().collect());
    (cost, s)
}

/// Whether mana is one way to pay it, or a part of one.
fn has_mana(c: &Cost) -> bool {
    match c {
        Cost::Mana(_) | Cost::Waterbend(_) => true,
        Cost::OneOf(ways) => ways.iter().flatten().any(has_mana),
        _ => false,
    }
}

/// The first component that can be paid in several ways, which symbol of it that is about, and
/// the ways.
fn open_part(cost: &[Cost]) -> Option<(usize, usize, Vec<Choice>)> {
    cost.iter().enumerate().find_map(|(c, x)| match x {
        Cost::OneOf(v) => Some((c, 0, (0..v.len()).map(Choice::PayWith).collect())),
        Cost::Mana(m) | Cost::Waterbend(m) => {
            let mut all = m.0.iter().map(|s| ways(*s)).enumerate();
            all.find(|(_, ways)| !ways.is_empty()).map(|(i, ways)| (c, i, ways))
        }
        _ => None,
    })
}

/// All that a cost can come to if some of its symbols can be paid for in several ways.
fn every_way(cost: Vec<Cost>) -> Vec<Vec<Cost>> {
    let Some((c, i, ways)) = open_part(&cost) else { return vec![cost] };
    let settled = ways.into_iter().flat_map(|way| {
        let mut cost = cost.clone();
        settle(&mut cost, c, i, way);
        every_way(cost)
    });
    settled.collect()
}

/// Replace symbol `i` of component `c` by the chosen way to pay for it, or all of a component
/// that offers several.
fn settle(cost: &mut Vec<Cost>, c: usize, i: usize, way: Choice) {
    if let (Cost::OneOf(v), Choice::PayWith(n)) = (&mut cost[c], way) {
        let one = std::mem::take(&mut v[n]);
        cost.splice(c..=c, one);
        return;
    }
    let (Cost::Mana(m) | Cost::Waterbend(m)) = &mut cost[c] else { unreachable!("a mana cost") };
    match way {
        Choice::PayMana(t) => m.0[i] = t.into(),
        Choice::PayGeneric(n) => m.0[i] = ManaSymbol::Generic(n),
        _ => {
            m.0[i] = ManaSymbol::Generic(0);
            cost.push(Cost::Life(Value::N(2)));
        }
    }
}

/// With as little mana as possible for symbols that can be paid in several ways.
fn settled_cheaply(cost: &[Cost]) -> Vec<Cost> {
    let mut out = vec![];
    for c in cost {
        out.push(match c {
            Cost::Mana(m) | Cost::Waterbend(m) => {
                let settled = |s: &ManaSymbol| match ways(*s).last() {
                    None => Some(*s),
                    Some(Choice::PayLife) => None,
                    Some(_) => Some(ManaSymbol::Generic(1)),
                };
                Cost::Mana(ManaCost(m.0.iter().filter_map(settled).collect()))
            }
            other => other.clone(),
        });
    }
    out
}

/// Separate the mana from the rest, with the most particular needs first.
pub(crate) fn split_cost(cost: &[Cost], x: usize) -> (Vec<Need>, Vec<Cost>) {
    let (mut mana, mut others) = (vec![], vec![]);
    for c in cost {
        match (c, others.iter_mut().find(|c| matches!(c, Cost::Loyalty(_)))) {
            (Cost::Mana(m), _) => mana.extend(needs(m, x)),
            (Cost::Waterbend(m), _) => {
                let water = |n| if n == Need::Any { Need::Water } else { n };
                mana.extend(needs(m, x).map(water));
            }
            // They are combined into one. [CR 606.5]
            (Cost::Loyalty(n), Some(Cost::Loyalty(all))) => {
                *all = Value::Sum(vec![all.clone(), n.clone()]);
            }
            (other, _) => others.push(other.clone()),
        }
    }
    mana.sort();
    (mana, others)
}

/// Take these symbols off, but leave at least that many mana. [CR 118.7a, 118.7b, 118.7c,
/// 118.7d]
pub(crate) fn reduce(mana: &mut Vec<Need>, by: &ManaCost, colored_only: bool, least: usize) {
    for n in needs(by, 0) {
        let same = mana.iter().position(|m| *m == n);
        // What nothing can be tapped for comes first.
        let generic = |n| mana.iter().position(|m| *m == n).filter(|_| !colored_only);
        let generic = || generic(Need::Any).or_else(|| generic(Need::Water));
        if let Some(i) = same.or_else(generic)
            && mana.len() > least
        {
            mana.remove(i);
        }
    }
}

fn needs(cost: &ManaCost, x: usize) -> impl Iterator<Item = Need> + '_ {
    cost.0.iter().flat_map(move |s| {
        let (need, n) = match *s {
            ManaSymbol::Generic(n) => (Need::Any, n as usize),
            ManaSymbol::X => (Need::Any, x),
            ManaSymbol::Colored(c) => (Need::Type(c.into()), 1),
            // [CR 107.4c]
            ManaSymbol::Colorless => (Need::Type(ManaType::Colorless), 1),
            ManaSymbol::Snow => (Need::Snow, 1),
            _ => unreachable!("symbols with several ways to pay are settled first"),
        };
        std::iter::repeat_n(need, n)
    })
}

/// Whether distinct sources can cover every part of the cost. A source is one
/// mana that may be any of several, or a helper. (Bipartite matching.)
/// [CR 107.4a, 107.4b, 107.4h]
fn covers(cost: &[Need], sources: &[Vec<Mana>], helpers: &[Helper]) -> bool {
    struct Table<'a> {
        cost: Vec<Need>,
        sources: &'a [Vec<Mana>],
        helpers: &'a [Helper],
    }
    impl Table<'_> {
        fn fits(&self, part: usize, s: usize) -> bool {
            let need = self.cost[part];
            match self.sources.get(s) {
                Some(v) => v.iter().any(|m| need.met_by(m)),
                None => self.helpers[s - self.sources.len()].pays_for(need),
            }
        }
        fn assign(&self, part: usize, used: &mut [Option<usize>], seen: &mut [bool]) -> bool {
            for s in 0..used.len() {
                if !seen[s] && self.fits(part, s) {
                    seen[s] = true;
                    if used[s].is_none_or(|other| self.assign(other, used, seen)) {
                        used[s] = Some(part);
                        return true;
                    }
                }
            }
            false
        }
    }
    let all = sources.len() + helpers.len();
    if cost.len() > all {
        return false;
    }
    // Without helpers, anything pays for generic mana.
    let picky = |n: &Need| *n != Need::Any || !helpers.is_empty();
    let table = Table { cost: cost.iter().copied().filter(picky).collect(), sources, helpers };
    let mut used = vec![None; all];
    (0..table.cost.len()).all(|p| table.assign(p, &mut used, &mut vec![false; all]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ManaType::*;

    // Both halves of a split card can have generic mana. [CR 118.7a]
    #[test]
    fn taking_generic_mana_off_a_cost() {
        for (cost, less, left) in [
            ("{5}{R}", 2, "{3}{R}"),
            ("{1}{R}", 2, "{0}{R}"),
            ("{3}{R}{3}{U}", 4, "{0}{R}{2}{U}"),
            ("{3}{R}{3}{U}", 1, "{2}{R}{3}{U}"),
        ] {
            let mut c: ManaCost = cost.parse().unwrap();
            take_generic(&mut c, less);
            assert_eq!(c, left.parse().unwrap(), "{cost} less {less}");
        }
    }

    // Colored mana that isn't asked for reduces the generic part instead.
    // [CR 118.7a, 118.7b, 118.7c, 118.7d]
    #[test]
    fn reducing_a_cost() {
        let cost = |s: &str| split_cost(&[Cost::Mana(s.parse().unwrap())], 0).0;
        let after = |from: &str, by: &str, colored_only, least| {
            let mut mana = cost(from);
            reduce(&mut mana, &by.parse().unwrap(), colored_only, least);
            mana
        };
        assert_eq!(after("{2}{U}{U}", "{3}", false, 0), cost("{U}{U}"));
        assert_eq!(after("{3}{R}", "{U}", false, 0), cost("{2}{R}"));
        assert_eq!(after("{3}{U}", "{U}{U}{U}", false, 0), cost("{1}"));
        assert_eq!(after("{1}{U}", "{U}{U}{U}", false, 0), cost("{0}"));
        assert_eq!(after("{2}{C}{G}", "{C}{C}", false, 0), cost("{1}{G}"));
        assert_eq!(after("{1}{G}", "{C}{C}", false, 0), cost("{G}"));
        assert_eq!(after("{3}{U}", "{U}{U}", true, 0), cost("{3}"));
        assert_eq!(after("{3}", "{4}", false, 1), cost("{1}"));
    }

    // [CR 107.4a, 107.4b, 107.4h]
    #[test]
    fn covering_a_cost() {
        let cost = |s: &str| split_cost(&[Cost::Mana(s.parse().unwrap())], 2).0;
        let covers = |cost: &[Need], sources: &[Vec<Mana>]| covers(cost, sources, &[]);
        let one = |kind| Mana { kind, source: ObjId(1), snow: false, rider: None, keep: None };
        let dual = vec![one(Green), one(White)];
        let g = vec![one(Green)];
        let r = vec![one(Red)];
        assert!(covers(&cost("{0}"), &[]));
        assert!(covers(&cost("{1}{G}"), &[r.clone(), g.clone()]));
        assert!(!covers(&cost("{G}{G}"), &[r.clone(), g.clone()]));
        assert!(!covers(&cost("{1}{G}"), std::slice::from_ref(&g)));
        // The dual land has to move from green to white.
        assert!(covers(&cost("{G}{W}"), &[dual.clone(), g.clone()]));
        assert!(!covers(&cost("{W}{W}"), &[dual, g.clone()]));
        assert!(!covers(&cost("{C}"), &[vec![one(White)]]), "colored mana can't pay {{C}}");
        assert!(covers(&cost("{1}"), &[vec![one(Colorless)]]));
        assert!(covers(&cost("{X}"), &[r.clone(), r.clone()]));
        assert!(!covers(&cost("{X}"), std::slice::from_ref(&r)));
        let snow = vec![Mana { snow: true, ..one(Green) }];
        assert!(!covers(&cost("{S}"), std::slice::from_ref(&g)));
        assert!(covers(&cost("{S}{G}"), &[g, snow.clone()]));
        assert!(!covers(&cost("{S}{G}"), &[r, snow]));
    }
}
