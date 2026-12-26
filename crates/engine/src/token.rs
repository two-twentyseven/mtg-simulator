//! Tokens and emblems: objects no card stands for (CR 111, 114).

use crate::{
    actions::Act,
    card::{
        Ability, Activated, Body, Cmp, Condition, Cost, Effect, Except, Filter, Keyword, MayPlay,
        Modify, Palette, Pick, Ref, Slot, Spending, Static, Triggered, Under, Until, Value, When,
    },
    keywords::Named,
    state::Zone,
    types::{CardType, CardTypes, Color, ColorSet, CounterKind, ManaType, Subtype, Supertypes},
    view::{Chars, Layout, Sides},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What token an effect creates.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Token {
    /// "Create a Treasure token." [CR 111.10]
    Named(Predefined),
    /// "A token that's a copy of" each of these. [CR 111.12, 707.2]
    CopyOf {
        of: Ref,
        #[serde(default)]
        except: Vec<Except>,
    },
    /// "Create a [name] token", if that is the name of a card. [CR 111.11]
    OfCard(Arc<str>),
    /// The effect describes it. [CR 111.3]
    New(Arc<TokenDef>),
}

/// The "text" of a token. What it leaves out, the token doesn't have. [CR 111.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenDef {
    /// Absent: its subtypes and the word "Token". [CR 111.4, 111.9]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Arc<str>>,
    #[serde(default, skip_serializing_if = "ColorSet::is_empty")]
    pub colors: ColorSet,
    #[serde(default, skip_serializing_if = "Supertypes::is_empty")]
    pub supertypes: Supertypes,
    pub types: CardTypes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtypes: Vec<Subtype>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<i32>,
    /// "Of the chosen type": that comes before its other subtypes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_type: Option<Slot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toughness: Option<Value>,
    /// The back face of a double-faced token. [CR 111.10i, 712.2]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Arc<TokenDef>>,
}

/// Tokens the rules define. Those whose abilities can't be expressed yet are
/// missing. [CR 111.10]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Predefined {
    /// [CR 111.10a]
    Treasure,
    /// [CR 111.10b]
    Food,
    /// [CR 111.10c]
    Gold,
    /// [CR 111.10d]
    Walker,
    /// [CR 111.10e]
    Shard,
    /// [CR 111.10f]
    Clue,
    /// [CR 111.10g]
    Blood,
    /// [CR 111.10h]
    Powerstone,
    /// Double-faced. [CR 111.10i, 701.53b]
    Incubator,
    /// Roles: Auras with only their own name. [CR 303.7, 111.10j]
    CursedRole,
    /// [CR 111.10k]
    MonsterRole,
    /// [CR 111.10m]
    RoyalRole,
    /// [CR 111.10n]
    SorcererRole,
    /// [CR 111.10p]
    VirtuousRole,
    /// [CR 111.10q]
    WickedRole,
    /// [CR 111.10r]
    YoungHeroRole,
    /// [CR 111.10s]
    Map,
    /// [CR 111.10t]
    Junk,
    /// [CR 111.10u]
    Lander,
    /// [CR 111.10v]
    Mutagen,
    /// [CR 111.10w]
    Vibranium,
    /// [CR 111.10x]
    Heartwood,
}

impl TokenDef {
    /// The characteristics, with the numbers worked out by `value`.
    pub fn chars(&self, value: &dyn Fn(&Value) -> i32) -> Chars {
        let name = self.name.clone().unwrap_or_else(|| {
            let words = self.subtypes.iter().map(|s| s.name()).chain(["Token"]);
            words.collect::<Vec<_>>().join(" ").into()
        });
        Chars {
            name,
            colors: self.colors,
            supertypes: self.supertypes,
            types: self.types,
            subtypes: self.subtypes.clone().into(),
            abilities: crate::keywords::printed(&self.abilities).into(),
            ids: None,
            cant_have: vec![],
            power: self.power.as_ref().map(value),
            toughness: self.toughness.as_ref().map(value),
            loyalty: self.loyalty,
            other: self.back.as_ref().map(|back| {
                let each = vec![Arc::new(back.chars(value))];
                Arc::new(Sides { layout: Layout::Back, each, reversed: false })
            }),
            ..Chars::none()
        }
    }
}

/// "[Act] [that]", once.
pub(crate) fn act(act: Act, what: Ref) -> Effect {
    Effect::Act { act, who: Ref::You, what, count: Value::N(1), kind: None, slot: None }
}

impl Predefined {
    // [CR 111.10j, 111.10k, 111.10p, 111.10q, 111.10r, 111.10t]
    /// [CR 111.10a, 111.10b, 111.10c, 111.10d, 111.10f, 111.10g, 111.10h, 111.10u,
    /// 111.10v, 111.10x]
    pub fn def(self) -> TokenDef {
        let artifact = |subtype: &str, ability| TokenDef {
            name: None,
            colors: ColorSet::EMPTY,
            supertypes: Supertypes::EMPTY,
            types: CardTypes::of(&[CardType::Artifact]),
            loyalty: None,
            chosen_type: None,
            subtypes: vec![subtype.parse().expect("the CR lists it")],
            abilities: vec![ability],
            power: None,
            toughness: None,
            back: None,
        };
        let ability = |cost: Vec<Cost>, body: Body, sorcery_speed| {
            Ability::Activated(Arc::new(Activated {
                sorcery_speed,
                ..Activated::new(cost, Arc::new(body))
            }))
        };
        let does = |e: Effect| Body { effects: [e].into(), ..Body::default() };
        let mana =
            |n: u32| Cost::Mana(crate::types::ManaCost(vec![crate::types::ManaSymbol::Generic(n)]));
        let this = || Cost::Sacrifice(Pick::this());
        let any = [Color::White, Color::Blue, Color::Black, Color::Red, Color::Green];
        let add = |of: &[Color]| Effect::AddManaOf {
            who: Ref::You,
            same: false,
            only: vec![],
            when_spent: None,
            keep: None,
            choices: Palette::These(of.iter().map(|c| ManaType::from(*c)).collect()),
            count: Value::N(1),
        };
        let draw = || Effect::Draw { who: Ref::You, count: Value::N(1), slot: None };
        let scry = || act(Act::Scry, Ref::This);
        let attacks = || When::Attacks {
            what: vec![Filter::This],
            whom: vec![],
            alone: false,
            first: false,
            with: vec![],
        };
        let one = || Some(Value::N(1));
        let boost = |n: Value| Modify::Boost { power: n.clone(), toughness: n };
        let triggered = |when, only_if, body| {
            Ability::Triggered(Arc::new(Triggered {
                when,
                only_if,
                body: Arc::new(body),
                zone: Zone::Battlefield,
                together: false,
                by_controller: false,
                per_turn: None,
                do_once: false,
            }))
        };
        // "Enchanted creature ..."
        let role = |name: &str, does: Vec<Modify>, more: Vec<Ability>| {
            let host = Filter::Among(Ref::Host(Box::new(Ref::This)));
            let enchanted = Static {
                what: vec![host],
                does,
                only_if: None,
                zone: Zone::Battlefield,
                elsewhere: false,
            };
            let own = [
                Ability::Enchant(vec![Filter::Type(CardType::Creature)]),
                Ability::Static(Arc::new(enchanted)),
            ];
            TokenDef {
                name: Some(name.into()),
                colors: ColorSet::EMPTY,
                supertypes: Supertypes::EMPTY,
                types: CardTypes::of(&[CardType::Enchantment]),
                loyalty: None,
                chosen_type: None,
                subtypes: ["Aura", "Role"].map(|s| s.parse().expect("the CR lists it")).to_vec(),
                abilities: own.into_iter().chain(more).collect(),
                power: None,
                toughness: None,
                back: None,
            }
        };
        match self {
            Predefined::Treasure => {
                artifact("Treasure", ability(vec![Cost::Tap, this()], does(add(&any)), false))
            }
            Predefined::Food => {
                let gain = Effect::GainLife { who: Ref::You, amount: Value::N(3) };
                artifact("Food", ability(vec![mana(2), Cost::Tap, this()], does(gain), false))
            }
            Predefined::Gold => artifact("Gold", ability(vec![this()], does(add(&any)), false)),
            Predefined::Walker => TokenDef {
                name: Some("Walker".into()),
                colors: ColorSet::of(&[Color::Black]),
                types: CardTypes::of(&[CardType::Creature]),
                loyalty: None,
                chosen_type: None,
                subtypes: vec!["Zombie".parse().expect("the CR lists it")],
                abilities: vec![],
                power: Some(Value::N(2)),
                toughness: Some(Value::N(2)),
                supertypes: Supertypes::EMPTY,
                back: None,
            },
            Predefined::Incubator => TokenDef {
                back: Some(Arc::new(TokenDef {
                    types: CardTypes::of(&[CardType::Artifact, CardType::Creature]),
                    abilities: vec![],
                    power: Some(Value::N(0)),
                    toughness: Some(Value::N(0)),
                    ..artifact("Phyrexian", Ability::Given)
                })),
                ..artifact(
                    "Incubator",
                    ability(vec![mana(2)], does(Effect::Transform(Ref::This)), false),
                )
            },
            Predefined::Shard => {
                let body = Body { effects: [scry(), draw()].into(), ..Body::default() };
                TokenDef {
                    types: CardTypes::of(&[CardType::Enchantment]),
                    ..artifact("Shard", ability(vec![mana(2), this()], body, false))
                }
            }
            Predefined::Map => {
                let yours = vec![Filter::Type(CardType::Creature), Filter::ControlledBy(Ref::You)];
                let body = Body {
                    targets: vec![crate::card::Target::one(yours)],
                    effects: [act(Act::Explore, Ref::Target(0))].into(),
                    ..Body::default()
                };
                artifact("Map", ability(vec![mana(1), Cost::Tap, this()], body, true))
            }
            Predefined::Clue => {
                artifact("Clue", ability(vec![mana(2), this()], does(draw()), false))
            }
            Predefined::Blood => {
                let discard = Cost::Discard(Pick::any());
                let cost = vec![mana(1), Cost::Tap, discard, this()];
                artifact("Blood", ability(cost, does(draw()), false))
            }
            // The same ability, but it is indestructible. [CR 111.10h, 111.10w]
            Predefined::Powerstone | Predefined::Vibranium => {
                let nonartifact = Filter::Not(Box::new(Filter::Type(CardType::Artifact)));
                let not = Spending::Except(Box::new(Spending::Cast(vec![nonartifact])));
                let add = Effect::AddManaOf {
                    who: Ref::You,
                    same: false,
                    only: vec![not],
                    when_spent: None,
                    keep: None,
                    choices: Palette::These(vec![ManaType::Colorless]),
                    count: Value::N(1),
                };
                let mana = ability(vec![Cost::Tap], does(add), false);
                if self == Predefined::Powerstone {
                    return artifact("Powerstone", mana);
                }
                let mut out = artifact("Vibranium", mana);
                out.abilities.insert(0, Ability::Keyword(Keyword::Indestructible));
                out
            }
            Predefined::CursedRole => {
                role("Cursed", vec![Modify::Base { power: one(), toughness: one() }], vec![])
            }
            Predefined::MonsterRole => {
                let trample = Modify::Gain(vec![Ability::Keyword(Keyword::Trample)]);
                role("Monster", vec![boost(Value::N(1)), trample], vec![])
            }
            Predefined::RoyalRole => {
                let ward = Modify::Gain(vec![Named::ward(1)]);
                role("Royal", vec![boost(Value::N(1)), ward], vec![])
            }
            Predefined::VirtuousRole => {
                let yours = Filter::ControlledBy(Ref::You);
                let all = Ref::All(vec![Filter::Type(CardType::Enchantment), yours]);
                role("Virtuous", vec![boost(Value::Count(all))], vec![])
            }
            Predefined::WickedRole => {
                let when = When::Moves {
                    resolving: false,
                    what: vec![Filter::This],
                    from: Some(Zone::Battlefield),
                    to: Some(Zone::Graveyard),
                };
                let lose = Effect::LoseLife {
                    who: Ref::Opponents,
                    amount: Value::N(1),
                    radiation: false,
                    slot: None,
                };
                let dies = triggered(when, None, does(lose));
                role("Wicked", vec![boost(Value::N(1))], vec![dies])
            }
            Predefined::SorcererRole => {
                let attacks = triggered(attacks(), None, does(scry()));
                let gain = Modify::Gain(vec![attacks]);
                role("Sorcerer", vec![boost(Value::N(1)), gain], vec![])
            }
            Predefined::YoungHeroRole => {
                let small = Condition::Compare(Value::Toughness(Ref::This), Cmp::Le, Value::N(3));
                let grow = Effect::PutCounters {
                    slot: None,
                    kind: CounterKind::new("+1/+1"),
                    count: Value::N(1),
                    on: Ref::This,
                };
                let attacks = triggered(attacks(), Some(small), does(grow));
                role("Young Hero", vec![Modify::Gain(vec![attacks])], vec![])
            }
            Predefined::Junk => {
                let exile = Effect::Move {
                    remembers: vec![],
                    tied_to: None,
                    still: false,
                    combat: None,
                    being: vec![],
                    face_down: None,
                    transformed: false,
                    counters: vec![],
                    random: false,
                    attached: None,
                    what: Ref::Top { of: Box::new(Ref::You), count: Box::new(Value::N(1)) },
                    to: Zone::Exile,
                    bottom: false,
                    nth: 0,
                    under: Under::You,
                    tapped: false,
                    slot: Some("it".into()),
                };
                let play = Effect::Rules {
                    each: None,
                    rules: vec![Ability::MayPlay(Arc::new(MayPlay {
                        what: Ref::Slot("it".into()),
                        by_owner: false,
                        later: false,
                        only_if: None,
                        paying: None,
                        word: None,
                        name: None,
                    }))],
                    until: Until::EndOfTurn,
                };
                let body = Body { effects: [exile, play].into(), ..Body::default() };
                artifact("Junk", ability(vec![Cost::Tap, this()], body, true))
            }
            Predefined::Lander => {
                let basic = Filter::Supertype(crate::types::Supertype::Basic);
                let find = Effect::Search {
                    who: Ref::You,
                    of: None,
                    optional: None,
                    zones: vec![Zone::Library],
                    what: vec![Filter::Type(CardType::Land), basic],
                    max: Value::N(1),
                    reveal: false,
                    again: false,
                    slot: "it".into(),
                };
                let put = Effect::Move {
                    remembers: vec![],
                    tied_to: None,
                    still: false,
                    combat: None,
                    being: vec![],
                    face_down: None,
                    transformed: false,
                    counters: vec![],
                    random: false,
                    attached: None,
                    what: Ref::Slot("it".into()),
                    to: Zone::Battlefield,
                    bottom: false,
                    nth: 0,
                    under: Under::You,
                    tapped: true,
                    slot: None,
                };
                let shuffle = Effect::Shuffle { who: Ref::You, except: None };
                let body = Body { effects: [find, put, shuffle].into(), ..Body::default() };
                artifact("Lander", ability(vec![mana(2), Cost::Tap, this()], body, false))
            }
            Predefined::Mutagen => {
                let put = Effect::PutCounters {
                    slot: None,
                    kind: CounterKind::new("+1/+1"),
                    count: Value::N(1),
                    on: Ref::Target(0),
                };
                let target = crate::card::Target::one(vec![Filter::Type(CardType::Creature)]);
                let body = Body { targets: vec![target], ..does(put) };
                artifact("Mutagen", ability(vec![mana(1), Cost::Tap, this()], body, true))
            }
            Predefined::Heartwood => TokenDef {
                colors: ColorSet::of(&[Color::Red, Color::Green]),
                ..artifact(
                    "Heartwood",
                    ability(vec![Cost::Tap], does(add(&[Color::Red, Color::Green])), false),
                )
            },
        }
    }
}
