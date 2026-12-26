//! Keyword abilities (CR 702). Some change what the rules themselves do, and the engine asks
//! for them where that is. The others stand for abilities that could be written out. What they
//! mean is data, in `keywords.ron`.
//!
//! An object has both the keyword ability and, directly after it, the abilities that it
//! means, which is where everything else finds them. They come and go together.

use crate::{
    card::{Ability, Activated, Cant, Cmp, Condition, Cost, Filter, Ref, Slot, Value, When},
    state::Zone,
    types::{CardType, Color, CounterKind, ManaCost, ManaSymbol},
    words,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::{Arc, LazyLock},
};

/// A keyword ability with something that differs from card to card, such as "cycling {2}" or
/// "protection from red". [CR 702.1a]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Named {
    written: Written,
    means: Arc<[Ability]>,
}

/// What a card says about it.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    pub word: Keyword,
    /// The [keyword] cost, without the other costs that the rules add. [CR 702.1a]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Vec<Cost>,
    /// The number after it. It is worked out again whenever it matters. [CR 702.1b]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<Value>,
    /// "From red", "[this] landwalk", "for artifacts".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub what: Vec<Filter>,
    /// What "this effect doesn't remove" from what has protection. [CR 702.16n, 702.16p]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spares: Vec<Filter>,
    /// "Forecast — [ability]": what the keyword is a part of. [CR 702.57a]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<Arc<Ability>>,
    /// What is printed below it, if that matters. Filled in when the card is read.
    /// [CR 702.165a]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub below: Vec<Ability>,
    /// Tells it apart from others with the same word on this object, for `Condition::Paid`
    /// and the like. The word itself if it isn't there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Slot>,
}

impl Written {
    fn plain(word: Keyword) -> Self {
        Written {
            word,
            cost: vec![],
            n: None,
            what: vec![],
            spares: vec![],
            ability: None,
            below: vec![],
            name: None,
        }
    }
}
impl Named {
    /// "Ward {n}", for what the rules themselves give it to.
    pub(crate) fn ward(n: u32) -> Ability {
        let ward = Written {
            cost: vec![Cost::Mana(ManaCost(vec![ManaSymbol::Generic(n)]))],
            ..Written::plain(Keyword::Ward)
        };
        Ability::Named(Arc::new(ward.try_into().expect("ward needs only a cost")))
    }
}

impl From<Named> for Written {
    fn from(n: Named) -> Self {
        n.written
    }
}
impl TryFrom<Written> for Named {
    type Error = String;
    fn try_from(written: Written) -> Result<Self, String> {
        let template = MEANINGS.get(&written.word).map_or(&[][..], |v| v);
        let fill = |a| {
            let meant = words::fill(a, &written)?;
            Ok(match written.word {
                Keyword::Chapter => chapter(meant, &written)?,
                Keyword::Visit => visit(meant, &written)?,
                _ => together(meant, written.ability.as_deref()),
            })
        };
        let means = template.iter().map(fill).collect::<Result<_, String>>()?;
        Ok(Named { means, written })
    }
}
impl std::ops::Deref for Named {
    type Target = Written;
    fn deref(&self) -> &Written {
        &self.written
    }
}

/// A chapter ability: what the card says it does, when there are as many lore counters.
/// [CR 107.15a, 107.15b, 715.2a, 715.2b]
fn chapter(meant: Ability, w: &Written) -> Result<Ability, String> {
    let (Ability::Triggered(t), Some(Value::N(n)), Some(Ability::Spell(body))) =
        (&meant, &w.n, w.ability.as_deref())
    else {
        return Err("Chapter needs a number and a spell ability".into());
    };
    let mut t = (**t).clone();
    if let When::CountersPut { nth, .. } = &mut t.when {
        *nth = Some(*n as u32);
    }
    t.body = body.clone();
    Ok(Ability::Triggered(Arc::new(t)))
}
/// A visit ability: what the card says it does. [CR 702.159a, 702.159b, 718.5]
fn visit(meant: Ability, w: &Written) -> Result<Ability, String> {
    let (Ability::Triggered(t), Some(Ability::Spell(body))) = (&meant, w.ability.as_deref()) else {
        return Err("Visit needs a spell ability".into());
    };
    Ok(Ability::Triggered(Arc::new(crate::card::Triggered { body: body.clone(), ..(**t).clone() })))
}
/// An activated ability with what its keyword adds to it. What gives the object an ability works
/// where that would. [CR 702.178b]
fn together(keyword: Ability, own: Option<&Ability>) -> Ability {
    if let (Ability::Static(k), Some(own)) = (&keyword, own)
        && let Some(zone) = match own {
            Ability::Activated(a) => Some(a.zone),
            Ability::Triggered(a) => Some(a.zone),
            Ability::Static(a) => Some(a.zone),
            _ => None,
        }
    {
        let mut k = (**k).clone();
        k.zone = zone;
        k.what.push(Filter::In(zone));
        return Ability::Static(Arc::new(k));
    }
    let (Ability::Activated(k), Some(Ability::Activated(own))) = (&keyword, own) else {
        return keyword;
    };
    let conditions: Vec<_> = k.only_if.iter().chain(&own.only_if).cloned().collect();
    Ability::Activated(Arc::new(Activated {
        anybody: false,
        cost: [&k.cost[..], &own.cost[..]].concat(),
        body: own.body.clone(),
        sorcery_speed: k.sorcery_speed || own.sorcery_speed,
        as_instant: k.as_instant || own.as_instant,
        per_turn: k.per_turn.or(own.per_turn),
        once: k.once || own.once,
        only_if: (!conditions.is_empty()).then_some(Condition::AllOf(conditions)),
        zone: k.zone,
        x: own.x.clone(),
        opponent: own.opponent.clone(),
    }))
}

/// What the keywords stand for. `Given` in the place of a cost, a number, or a filter is what
/// the card says there, and the name "#name" is the ability's own.
static MEANINGS: LazyLock<BTreeMap<Keyword, Vec<Ability>>> = LazyLock::new(|| {
    let read = ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .with_default_extension(ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES)
        .from_str(include_str!("keywords.ron"));
    read.unwrap_or_else(|e| panic!("keywords.ron: {e}"))
});
/// Those whose meaning refers to "#name".
static NAMED: LazyLock<BTreeSet<Keyword>> = LazyLock::new(|| {
    let named = |(k, v): (&Keyword, &Vec<Ability>)| v.iter().any(words::is_named).then_some(*k);
    MEANINGS.iter().filter_map(named).collect()
});
/// The same for the words that need nothing from the card.
static PLAIN: LazyLock<BTreeMap<Keyword, Vec<Ability>>> = LazyLock::new(|| {
    let fill = |(k, v): (&Keyword, &Vec<Ability>)| {
        let none = Written::plain(*k);
        let v: Result<_, _> = v.iter().map(|a| words::fill(a, &none)).collect();
        Some((*k, v.ok()?))
    };
    MEANINGS.iter().filter_map(fill).collect()
});

impl Ability {
    /// Which keyword ability it is, if it is one.
    pub fn word(&self) -> Option<Keyword> {
        match self {
            Ability::Keyword(k) => Some(*k),
            Ability::Named(n) => Some(n.word),
            Ability::Landwalk(_) => Some(Keyword::Landwalk),
            Ability::Enchant(_) => Some(Keyword::Enchant),
            Ability::Morph { disguise: true, .. } => Some(Keyword::Disguise),
            Ability::Morph { mega: false, .. } => Some(Keyword::Morph),
            Ability::Morph { mega: true, .. } => Some(Keyword::Megamorph),
            _ => None,
        }
    }
    /// Whether it is this keyword ability, or a variant of it. [CR 702.1c]
    pub fn is(&self, k: Keyword) -> bool {
        self.word().is_some_and(|w| w.is(k))
    }
    /// The abilities that it stands for.
    pub(crate) fn means(&self) -> &[Ability] {
        match self {
            Ability::Keyword(k) => k.means(),
            Ability::Named(n) => &n.means,
            _ => &[],
        }
    }
}

/// How many of the abilities after the one at `i` are what that means.
pub(crate) fn meant(all: &[Ability], i: usize) -> usize {
    let rest = &all[i + 1..];
    let mut n = 0;
    for a in all[i].means() {
        if rest.get(n) == Some(a) {
            n += 1;
        }
    }
    n
}
/// What is printed on something, where backup abilities know what is below them. Not for what
/// it gains. [CR 702.165a, 702.165b, 702.165c]
pub(crate) fn printed(all: &[Ability]) -> Vec<Ability> {
    let all = told_apart(all);
    let filled = all.iter().enumerate().map(|(i, a)| match a {
        Ability::Named(n) if n.word == Keyword::Backup => {
            let others = all[i + 1..].iter().filter(|a| !a.is(Keyword::Backup));
            let written = Written { below: others.cloned().collect(), ..n.written.clone() };
            let n = Named::try_from(written).expect("it could be read without that");
            Ability::Named(Arc::new(n))
        }
        a => a.clone(),
    });
    spelled_out(&filled.collect::<Vec<_>>())
}
/// Several with the same word get names of their own, if what they mean refers to a name.
/// [CR 607.1, 702.152b, 702.153b, 702.157b, 702.175b]
fn told_apart(all: &[Ability]) -> Vec<Ability> {
    let mut seen: Vec<Slot> = vec![];
    let one = |a: &Ability| {
        let Some(word) = a.word().filter(|w| NAMED.contains(w)) else { return a.clone() };
        let plain: Slot = format!("{word:?}").into();
        let name = match a {
            Ability::Named(n) => n.name.clone().unwrap_or_else(|| plain.clone()),
            _ => plain.clone(),
        };
        if !seen.contains(&name) {
            seen.push(name);
            return a.clone();
        }
        let mut free = (2..).map(|n| Slot::from(format!("{plain}#{n}")));
        let name = free.find(|n| !seen.contains(n)).expect("there are enough numbers");
        seen.push(name.clone());
        let written = match a {
            Ability::Named(n) => n.written.clone(),
            _ => Written::plain(word),
        };
        let n = Named::try_from(Written { name: Some(name), ..written });
        Ability::Named(Arc::new(n.expect("it could be read with another name")))
    };
    all.iter().map(one).collect()
}
/// With what the keyword abilities mean after each of them.
pub(crate) fn spelled_out(all: &[Ability]) -> Vec<Ability> {
    all.iter().flat_map(|a| std::iter::once(a).chain(a.means()).cloned()).collect()
}
/// Where each ability is together with what it means.
pub(crate) fn places(all: &[Ability]) -> impl Iterator<Item = Range<usize>> {
    let mut next = 0;
    std::iter::from_fn(move || {
        let start = next;
        (start < all.len()).then(|| {
            next = start + 1 + meant(all, start);
            start..next
        })
    })
}
/// Only what is written: the opposite.
pub(crate) fn written(all: &[Ability]) -> Vec<Ability> {
    places(all).map(|p| all[p.start].clone()).collect()
}

/// The word for a keyword ability.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Keyword {
    /// [CR 702.2]
    Deathtouch,
    /// [CR 702.3]
    Defender,
    /// [CR 702.4]
    DoubleStrike,
    /// "Cycling [cost]". [CR 702.29]
    Cycling,
    /// "[Type]cycling [cost]", a variant of cycling. [CR 702.29e]
    Typecycling,
    /// "Echo [cost]". [CR 702.30]
    Echo,
    /// Written as `Ability::Enchant`. [CR 702.5]
    Enchant,
    /// "Equip [cost]", or "equip [quality] [cost]". [CR 702.6]
    Equip,
    /// "Equip planeswalker [cost]". [CR 702.6e]
    EquipPlaneswalker,
    /// [CR 702.25]
    Flanking,
    /// [CR 702.11]
    Hexproof,
    /// "Hexproof from [quality]". [CR 702.11d]
    HexproofFrom,
    /// [CR 702.12]
    Indestructible,
    /// [CR 702.90]
    Infect,
    /// [CR 702.15]
    Lifelink,
    /// "Rampage N". [CR 702.23]
    Rampage,
    /// "Bushido N". [CR 702.45]
    Bushido,
    /// "Frenzy N". [CR 702.68]
    Frenzy,
    /// [CR 702.83]
    Exalted,
    /// "Annihilator N". [CR 702.86]
    Annihilator,
    /// [CR 702.91]
    BattleCry,
    /// [CR 702.93]
    Undying,
    /// [CR 702.100]
    Evolve,
    /// [CR 702.101]
    Extort,
    /// [CR 702.105]
    Dethrone,
    /// "Outlast [cost]". [CR 702.107]
    Outlast,
    /// [CR 702.108]
    Prowess,
    /// [CR 702.110]
    Exploit,
    /// "Renown N". [CR 702.112]
    Renown,
    /// [CR 702.114]
    Devoid,
    /// [CR 702.115]
    Ingest,
    /// [CR 702.116]
    Myriad,
    /// [CR 702.121]
    Melee,
    /// "Fabricate N". [CR 702.123]
    Fabricate,
    /// "Afflict N". [CR 702.130]
    Afflict,
    /// [CR 702.134]
    Mentor,
    /// "Afterlife N". [CR 702.135]
    Afterlife,
    /// [CR 702.147]
    Decayed,
    /// [CR 702.149]
    Training,
    /// [CR 702.39]
    Provoke,
    /// "Soulshift N". [CR 702.46]
    Soulshift,
    /// "Poisonous N". [CR 702.70]
    Poisonous,
    /// [CR 702.79]
    Persist,
    /// "Amplify N". [CR 702.38]
    Amplify,
    /// "Modular N". [CR 702.43]
    Modular,
    /// "Fading N". [CR 702.32]
    Fading,
    /// "Vanishing N". [CR 702.63]
    Vanishing,
    /// "Cumulative upkeep [cost]". [CR 702.24]
    CumulativeUpkeep,
    /// [CR 702.44]
    Sunburst,
    /// "Bloodthirst N". [CR 702.54]
    Bloodthirst,
    /// "Graft N". [CR 702.58]
    Graft,
    /// [CR 702.73]
    Changeling,
    /// [CR 702.55]
    Haunt,
    /// "Hideaway N". [CR 702.75]
    Hideaway,
    /// "Miracle [cost]". [CR 702.94]
    Miracle,
    /// [CR 702.95]
    Soulbond,
    /// "Bestow [cost]". [CR 702.103]
    Bestow,
    /// "Splice onto [what] [cost]". [CR 702.47]
    Splice,
    /// [CR 702.132]
    Assist,
    /// [CR 702.99]
    Cipher,
    /// "Cleave [cost]". What is in square brackets is `Filter::Bracketed`. [CR 702.148]
    Cleave,
    /// [CR 702.150]
    Compleated,
    /// [CR 702.50]
    Epic,
    /// "Aura swap [cost]". [CR 702.65]
    AuraSwap,
    /// "Encore [cost]". [CR 702.141]
    Encore,
    /// [CR 702.154]
    Enlist,
    /// "Backup N". The abilities below it are what it gives to another creature. [CR 702.165]
    Backup,
    /// "Champion [object]". [CR 702.72]
    Champion,
    /// "Devour N". [CR 702.82]
    Devour,
    /// "Devour [quality] N", a variant of devour. [CR 702.82c]
    DevourQuality,
    /// [CR 702.98]
    Unleash,
    /// "Tribute N". [CR 702.104]
    Tribute,
    /// [CR 702.136]
    Riot,
    /// [CR 702.156]
    Ravenous,
    /// "Buyback [cost]". [CR 702.27]
    Buyback,
    /// "Kicker [cost]". [CR 702.33]
    Kicker,
    /// "Sticker kicker [cost]", a variant of kicker. [CR 702.33h]
    StickerKicker,
    /// "Multikicker [cost]", a variant of kicker. [CR 702.33c]
    Multikicker,
    /// "Flashback [cost]". [CR 702.34]
    Flashback,
    /// [CR 702.133]
    JumpStart,
    /// The keyword ability itself does nothing: the rules ask for it. [CR 702.102]
    Fuse,
    /// On the right half of a split card. [CR 702.127]
    Aftermath,
    /// "Disturb [cost]". [CR 702.146]
    Disturb,
    /// "More Than Meets the Eye [cost]". [CR 702.162]
    MoreThanMeetsTheEye,
    /// The rules turn it as it becomes night, or day. [CR 702.145b, 702.145c, 702.145d]
    Daybound,
    /// [CR 702.145e, 702.145f, 702.145g]
    Nightbound,
    /// "Craft with [what] [cost]", `n` of them. [CR 702.167]
    Craft,
    /// "Level up [cost]". The level symbols of the card are `Ability::Static`, with the abilities,
    /// power, and toughness beside them; everything else works as on any card.
    /// [CR 107.8, 107.8a, 107.8b, 702.87, 711.2a, 711.2b, 711.4, 711.5, 711.6]
    LevelUp,
    /// "[Cost]: Level N": the activated ability. What the Class has from that level on is
    /// `Ability::Static`, and what it always has is written like on any card. [CR 107.16, 107.16a, 717.2, 717.3]
    ClassLevel,
    /// "Solved — [ability]". "To solve" is a triggered ability that makes it `Designation::Solved`.
    /// [CR 702.169, 720.3a]
    Solved,
    /// The station symbols are `Ability::Static`. [CR 702.184, 722.2a, 722.2b, 722.2c, 722.4]
    Station,
    /// "{rN} — [effect]", with that as the spell ability `ability`. One for each number.
    /// [CR 107.15, 715.2, 715.2c]
    Chapter,
    /// [CR 702.159]
    Visit,
    /// [CR 702.155]
    ReadAhead,
    /// [CR 702.161]
    LivingMetal,
    /// [CR 702.81]
    Retrace,
    /// "Escape [cost]". [CR 702.138]
    Escape,
    /// "Evoke [cost]". [CR 702.74]
    Evoke,
    /// "Dash [cost]". [CR 702.109]
    Dash,
    /// "Blitz [cost]". [CR 702.152]
    Blitz,
    /// "Spectacle [cost]". [CR 702.137]
    Spectacle,
    /// "Surge [cost]". [CR 702.117]
    Surge,
    /// [CR 702.88]
    Rebound,
    /// [CR 702.40]
    Storm,
    /// [CR 702.69]
    Gravestorm,
    /// "Replicate [cost]". [CR 702.56]
    Replicate,
    /// [CR 702.78]
    Conspire,
    /// "Casualty N". [CR 702.153]
    Casualty,
    /// [CR 702.144]
    Demonstrate,
    /// [CR 702.85]
    Cascade,
    /// "Ripple N". [CR 702.60]
    Ripple,
    /// [CR 702.61]
    SplitSecond,
    /// "Affinity for [what]". [CR 702.41]
    Affinity,
    /// [CR 702.125]
    Undaunted,
    /// [CR 702.51]
    Convoke,
    /// [CR 702.66]
    Delve,
    /// [CR 702.126]
    Improvise,
    /// [CR 702.166]
    Bargain,
    /// "Entwine [cost]". [CR 702.42]
    Entwine,
    /// "Escalate [cost]". [CR 702.120]
    Escalate,
    /// The costs are those of the modes. [CR 702.172]
    Spree,
    /// The costs are those of the modes. [CR 702.183]
    Tiered,
    /// "Prowl [cost]". [CR 702.76]
    Prowl,
    /// "Freerunning [cost]". [CR 702.173]
    Freerunning,
    /// "Overload [cost]". [CR 702.96]
    Overload,
    /// "Mutate [cost]". [CR 702.140]
    Mutate,
    /// "Awaken N—[cost]". [CR 702.113]
    Awaken,
    /// "Emerge [cost]". [CR 702.119]
    Emerge,
    /// "Emerge from [what] [cost]", a variant of emerge. [CR 702.119b]
    EmergeFrom,
    /// "[What] offering". [CR 702.48]
    Offering,
    /// "Madness [cost]". [CR 702.35]
    Madness,
    /// "Ninjutsu [cost]". [CR 702.49]
    Ninjutsu,
    /// "Commander ninjutsu [cost]". [CR 702.49d]
    CommanderNinjutsu,
    /// How a deck can have two commanders. These are the ones without a name of their own, those
    /// with the name of another card as `what`, and those of the form "partner—[text]".
    /// [CR 702.124a, 702.124f, 702.124h, 702.124i, 702.124j]
    Partner,
    PartnerWith,
    CharacterSelect,
    FatherAndSon,
    FriendsForever,
    Survivors,
    /// [CR 702.124k]
    ChooseABackground,
    /// [CR 702.124m]
    DoctorsCompanion,
    /// "Dredge N". [CR 702.52]
    Dredge,
    /// "Transmute [cost]". [CR 702.53]
    Transmute,
    /// "Forecast — [activated ability]". [CR 702.57]
    Forecast,
    /// "Recover [cost]". [CR 702.59]
    Recover,
    /// "Transfigure [cost]". [CR 702.71]
    Transfigure,
    /// "Reinforce N—[cost]". [CR 702.77]
    Reinforce,
    /// "Unearth [cost]". [CR 702.84]
    Unearth,
    /// "Scavenge [cost]". [CR 702.97]
    Scavenge,
    /// "Embalm [cost]". [CR 702.128]
    Embalm,
    /// "Eternalize [cost]". [CR 702.129]
    Eternalize,
    /// "Harmonize [cost]". [CR 702.180]
    Harmonize,
    /// "Mayhem [cost]". [CR 702.187b]
    Mayhem,
    /// "Mayhem" without a cost. [CR 702.187c]
    MayhemFree,
    /// "Web-slinging [cost]". [CR 702.188]
    WebSlinging,
    /// "Absorb N". [CR 702.64]
    Absorb,
    /// "Fortify [cost]". [CR 702.67]
    Fortify,
    /// [CR 702.89]
    UmbraArmor,
    /// [CR 702.92]
    LivingWeapon,
    /// "For Mirrodin!" [CR 702.163]
    ForMirrodin,
    /// [CR 702.182]
    JobSelect,
    /// "Crew N". [CR 702.122]
    Crew,
    /// "Saddle N". [CR 702.171]
    Saddle,
    /// "Reconfigure [cost]". [CR 702.151]
    Reconfigure,
    /// "Mobilize N". [CR 702.181]
    Mobilize,
    /// "Squad [cost]". [CR 702.157]
    Squad,
    /// "Offspring [cost]". [CR 702.175]
    Offspring,
    /// "Impending N—[cost]". [CR 702.176]
    Impending,
    /// "Boast — [activated ability]". [CR 702.142]
    Boast,
    /// "Exhaust — [activated ability]". [CR 702.177]
    Exhaust,
    /// [CR 702.131]
    Ascend,
    /// [CR 702.195]
    Storied,
    /// "Start your engines!" [CR 702.179]
    StartYourEngines,
    /// "Max speed — [ability]". [CR 702.178]
    MaxSpeed,
    /// "∞ — [ability]". [CR 702.186]
    Infinity,
    /// "Firebending N". [CR 702.189]
    Firebending,
    /// "Sneak [cost]". [CR 702.190]
    Sneak,
    /// [CR 702.191]
    Increment,
    /// [CR 702.192]
    Paradigm,
    /// "Power-up — [activated ability]". [CR 702.193]
    PowerUp,
    /// "Teamwork N". [CR 702.194]
    Teamwork,
    /// "Beam me up [cost]". [CR 702.196]
    BeamMeUp,
    /// "Gift a [something]", with what the promised player, `PaidWith("Gift")`, gets as the effects
    /// of `ability`. [CR 702.174]
    Gift,
    /// "Suspend N—[cost]". [CR 702.62]
    Suspend,
    /// Suspend without a number or a cost, as effects give it to a card in exile.
    SuspendOnly,
    /// "Foretell [cost]". [CR 702.143]
    Foretell,
    /// "Plot [cost]". [CR 702.170]
    Plot,
    /// "Warp [cost]". [CR 702.185]
    Warp,
    /// [CR 702.26]
    Phasing,
    /// [CR 702.22]
    Banding,
    /// "Bands with other [quality]". [CR 702.22b]
    BandsWithOther,
    /// "Protection from [quality]", or from everything without one. [CR 702.16]
    Protection,
    /// [CR 702.18]
    Shroud,
    /// "Toxic N". [CR 702.164]
    Toxic,
    /// [CR 702.80]
    Wither,
    /// Written as `Ability::Landwalk`. [CR 702.14]
    Landwalk,
    /// Written as `Ability::Morph`. [CR 702.37]
    Morph,
    /// A variant of morph. [CR 702.37b]
    Megamorph,
    /// Written as `Ability::Morph`, too. [CR 702.168]
    Disguise,
    /// "Ward [cost]". [CR 702.21]
    Ward,
    /// [CR 702.36]
    Fear,
    /// [CR 702.7]
    FirstStrike,
    /// [CR 702.8]
    Flash,
    /// [CR 702.9]
    Flying,
    /// [CR 702.10]
    Haste,
    /// [CR 702.31]
    Horsemanship,
    /// [CR 702.13]
    Intimidate,
    /// [CR 702.111]
    Menace,
    /// [CR 702.17]
    Reach,
    /// [CR 702.28]
    Shadow,
    /// [CR 702.118]
    Skulk,
    /// [CR 702.158]
    SpaceSculptor,
    /// [CR 702.19]
    Trample,
    /// [CR 702.19c]
    TrampleOverPlaneswalkers,
    /// [CR 702.20]
    Vigilance,
}

impl Keyword {
    /// The keyword ability that this is a variant of, which is found where that is looked
    /// for. [CR 702.6e, 702.11e, 702.19c, 702.29f, 702.33c, 702.37b]
    pub fn variant_of(self) -> Option<Self> {
        Some(match self {
            Keyword::Typecycling => Keyword::Cycling,
            Keyword::Multikicker | Keyword::StickerKicker => Keyword::Kicker,
            Keyword::SuspendOnly => Keyword::Suspend,
            Keyword::EmergeFrom => Keyword::Emerge,
            Keyword::DevourQuality => Keyword::Devour, // [CR 702.82c]
            Keyword::MayhemFree => Keyword::Mayhem,
            Keyword::BandsWithOther => Keyword::Banding,
            Keyword::HexproofFrom => Keyword::Hexproof,
            Keyword::Megamorph => Keyword::Morph,
            Keyword::CommanderNinjutsu => Keyword::Ninjutsu,
            // [CR 702.124n]
            Keyword::PartnerWith
            | Keyword::CharacterSelect
            | Keyword::FatherAndSon
            | Keyword::FriendsForever
            | Keyword::Survivors => Keyword::Partner,
            Keyword::EquipPlaneswalker => Keyword::Equip,
            Keyword::TrampleOverPlaneswalkers => Keyword::Trample,
            _ => return None,
        })
    }
    pub(crate) fn is(self, k: Keyword) -> bool {
        self == k || self.variant_of() == Some(k)
    }
    pub(crate) fn means(self) -> &'static [Ability] {
        PLAIN.get(&self).map_or(&[], |v| v)
    }

    /// The keyword that a counter of this kind gives. [CR 122.1b]
    pub fn from_counter(kind: &CounterKind) -> Option<Self> {
        Some(match kind.name() {
            "deathtouch" => Keyword::Deathtouch,
            "double strike" => Keyword::DoubleStrike,
            "first strike" => Keyword::FirstStrike,
            "menace" => Keyword::Menace,
            "trample" => Keyword::Trample,
            "flying" => Keyword::Flying,
            "haste" => Keyword::Haste,
            "reach" => Keyword::Reach,
            "vigilance" => Keyword::Vigilance,
            "hexproof" => Keyword::Hexproof,
            "indestructible" => Keyword::Indestructible,
            "lifelink" => Keyword::Lifelink,
            "shadow" => Keyword::Shadow,
            "decayed" => Keyword::Decayed,
            "exalted" => Keyword::Exalted,
            _ => return None,
        })
    }

    /// What a keyword that is about who can attack or block means. `Filter::This` is the
    /// creature that has it.
    pub(crate) fn expands(self) -> &'static [Ability] {
        static ALL: LazyLock<BTreeMap<Keyword, Vec<Ability>>> = LazyLock::new(|| {
            let this = || vec![Filter::This];
            let has = Filter::Has;
            let not = |f| Filter::Not(Box::new(f));
            let except = |v| vec![not(Filter::OneOf(v))];
            let artifact = || Filter::Type(CardType::Artifact);
            // "This can't be blocked by ..."
            let by = |what| Cant::Block { what, whom: this() };
            let power = Box::new(Filter::Power(Cmp::Le, Value::Power(Ref::This)));
            let all = [
                // [CR 702.3b, 702.3c]
                (Keyword::Defender, vec![Cant::Attack { what: this(), whom: None }]),
                // [CR 702.9b, 702.9c, 702.17b]
                (
                    Keyword::Flying,
                    vec![by(except(vec![has(Keyword::Flying), has(Keyword::Reach)]))],
                ),
                // [CR 702.36b, 702.36c]
                (Keyword::Fear, vec![by(except(vec![artifact(), Filter::Color(Color::Black)]))]),
                // [CR 702.13b, 702.13c]
                (
                    Keyword::Intimidate,
                    vec![by(except(vec![artifact(), Filter::SharesColor(Ref::This)]))],
                ),
                // [CR 702.31b, 702.31c]
                (Keyword::Horsemanship, vec![by(vec![not(has(Keyword::Horsemanship))])]),
                // [CR 702.28b, 702.28c]
                (
                    Keyword::Shadow,
                    vec![
                        by(vec![not(has(Keyword::Shadow))]),
                        Cant::Block { what: this(), whom: vec![not(has(Keyword::Shadow))] },
                    ],
                ),
                // [CR 702.118b, 702.118c]
                (Keyword::Skulk, vec![by(vec![Filter::Not(power)])]),
                // [CR 702.111b, 702.111c]
                (Keyword::Menace, vec![Cant::BeBlockedByFewerThan { n: 2, what: this() }]),
            ];
            let cant = |what| Ability::Cant {
                what,
                only_if: None,
                unless_paid: None,
                zone: Zone::Battlefield,
            };
            all.map(|(k, v)| (k, v.into_iter().map(cant).collect())).into()
        });
        ALL.get(&self).map_or(&[], |v| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cycling(cost: &str) -> Result<Named, String> {
        let cost = vec![Cost::Mana(cost.parse().unwrap())];
        Written {
            word: Keyword::Cycling,
            cost,
            n: None,
            what: vec![],
            spares: vec![],
            ability: None,
            below: vec![],
            name: None,
        }
        .try_into()
    }

    // [CR 702.1a]
    #[test]
    fn what_a_card_says_is_filled_in() {
        assert!(MEANINGS.len() > 5);
        let two = cycling("{2}").unwrap();
        let [Ability::Activated(a)] = &two.means[..] else { panic!("{:?}", two.means) };
        assert_eq!(a.cost[0], two.cost[0]);
        assert!(matches!(&a.cost[1..], [Cost::Discard(_)]));
        let none = Written { cost: vec![], ..two.written.clone() };
        assert_eq!(Named::try_from(none).unwrap_err(), "Cycling needs a cost");
    }

    #[test]
    fn written_and_spelled_out() {
        let named = Ability::Named(Arc::new(cycling("{2}").unwrap()));
        let all = [Ability::Keyword(Keyword::Flying), named, Ability::Keyword(Keyword::Flanking)];
        let out = spelled_out(&all);
        assert_eq!(out.len(), 5);
        assert_eq!(places(&out).collect::<Vec<_>>(), [0..1, 1..3, 3..5]);
        assert_eq!(written(&out), all);
    }
}
