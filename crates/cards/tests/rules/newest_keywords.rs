//! What players have for the rest of the game, speed, and keywords of recent sets.
//! CR 702.131, 702.174, 702.178, 702.179, 702.186, 702.189-702.196.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{Color, Designation},
};

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Nope", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Counter(Target(0))])]),
  (name: "Drain", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseLife(who: Opponents, amount: N(1))])]),
  (name: "Nitro", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [IncreaseSpeed(by: N(2))])]),
  (name: "Herald", types: [Creature], power: 0, toughness: 5, abilities: [
    Triggered(when: Moves(what: [This], to: Battlefield),
      only_if: Is(You, [Designated(CitysBlessing)]),
      body: (effects: [GainLife(who: You, amount: N(5))]))], mana_cost: "{0}"),
  (name: "Fire Lord", types: [Enchantment], abilities: [
    Triggered(when: Does(act: Firebend, who: You),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Copycat", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Copy(what: Target(0), new_targets: true)])]),
  (name: "Walker", types: [Planeswalker], loyalty: 3),
  (name: "Quick", types: [Enchantment], abilities: [AsThoughFlash(of: Spells(cast_by: You))]),
  (name: "Free Lesson", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))]), Keyword(Paradigm)]),
]"#;

/// Whether to pay an optional cost.
trait Optional {
    fn optional(&mut self, paid: bool) -> &mut Self;
}
impl Optional for Play {
    #[track_caller]
    fn optional(&mut self, paid: bool) -> &mut Self {
        let p = self.decision().player;
        self.expects(p, Reason::OptionalCosts);
        let c = if paid { self.options()[0] } else { Choice::Done };
        self.choose(c);
        if self.decision().reason == Reason::OptionalCosts {
            self.choose(Choice::Done);
        }
        self
    }
}
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Forest").library(B, "20 Forest")
}
fn blessed(s: &Play, p: PlayerId) -> bool {
    s.game.player(p).designations.contains(Designation::CitysBlessing)
}
fn storied(s: &Play, p: PlayerId) -> bool {
    s.game.player(p).designations.contains(Designation::EnduringStory)
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn has(s: &Play, name: &str, k: Keyword) -> bool {
    s.game.chars(s.permanent(name)).has(k)
}
fn controller(s: &Play, name: &str) -> PlayerId {
    s.game.object(s.permanent(name)).unwrap().controller.unwrap()
}
fn hand(s: &Play, p: PlayerId) -> usize {
    s.names(p, Zone::Hand).len()
}

// ---- Ascend ----

// "Any time you control ten or more permanents and you don't have the city's blessing, you get the
// city's blessing for the rest of the game." [CR 702.131b, 702.131c]
#[test]
fn ascend() {
    let s = scene().battlefield(A, "Skymarcher Aspirant; 8 Forest").battlefield(B, "10 Forest");
    let mut s = s.hand(A, "Memnite; 2 Kill").start(A, PrecombatMain);
    assert!(!blessed(&s, A) && !has(&s, "Skymarcher Aspirant", Keyword::Flying));
    s.cast(A, "Memnite").resolve();
    // It doesn't use the stack.
    assert!(s.stack().is_empty() && blessed(&s, A));
    assert!(has(&s, "Skymarcher Aspirant", Keyword::Flying));
    s.cast_at(A, "Kill", "Memnite").resolve().cast_at(A, "Kill", "Skymarcher Aspirant").resolve();
    assert!(blessed(&s, A));
    assert!(!blessed(&s, B), "nothing of theirs has ascend");
    assert!(s.game.observe(B).players[0].designations.contains(Designation::CitysBlessing));
}
// "Continuous effects are reapplied before the game checks to see if ... preceding events have
// matched any trigger conditions." The tenth permanent sees that its controller has it.
// [CR 702.131d]
#[test]
fn the_blessing_comes_before_triggers() {
    for (lands, life) in [("8 Forest", 25), ("7 Forest", 20)] {
        let s = scene().battlefield(A, "Skymarcher Aspirant").battlefield(A, lands);
        let mut s = s.hand(A, "Herald").start(A, PrecombatMain);
        s.cast(A, "Herald").resolve();
        if !s.stack().is_empty() {
            s.resolve();
        }
        assert_eq!(s.life(A), life);
    }
}
// On a sorcery, it is a spell ability: only as it resolves. [CR 702.131a]
#[test]
fn secrets_of_the_golden_city() {
    for (lands, cards) in [("10 Island", 3), ("9 Island", 2)] {
        let s = scene().battlefield(A, lands).hand(A, "Secrets of the Golden City");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Secrets of the Golden City");
        assert!(!blessed(&s, A));
        s.resolve();
        assert_eq!((hand(&s, A), blessed(&s, A)), (cards, cards == 3));
    }
}

// ---- Storied ----

// "Any time you control three or more permanents that are artifacts, Sagas, and/or legendary":
// each counts once. [CR 702.195a, 702.195b, 702.195c]
#[test]
fn storied_creatures() {
    let s = scene().battlefield(A, "Ori, Keeper of Songs; Forest; Memnite");
    let mut s = s.hand(A, "Thorin Oakenshield; Kill").battlefield(A, "Mountain; Plains");
    let mut s = {
        s = s.battlefield(B, "3 Memnite");
        s.start(A, PrecombatMain)
    };
    assert!(!storied(&s, A) && pt(&s, "Ori, Keeper of Songs") == (3, 3));
    s.cast(A, "Thorin Oakenshield").resolve();
    assert!(storied(&s, A) && !storied(&s, B));
    assert_eq!(pt(&s, "Ori, Keeper of Songs"), (4, 3));
    assert!(has(&s, "Ori, Keeper of Songs", Keyword::Vigilance));
    s.cast_at(A, "Kill", "Thorin Oakenshield").resolve();
    assert_eq!(pt(&s, "Ori, Keeper of Songs"), (4, 3), "for the rest of the game");
}

// ---- Speed ----

// [CR 702.179a, 702.179b, 702.179d, 702.179e, 704.5aa]
#[test]
fn start_your_engines() {
    let s = scene().battlefield(A, "Walking Sarcophagus").hand(A, "7 Drain");
    let mut s = s.start(A, Upkeep);
    assert_eq!([A, B].map(|p| s.game.player(p).speed), [Some(1), None]);
    s.cast(A, "Drain").resolve();
    // A triggered ability without a source.
    assert_eq!((s.stack().len(), s.game.player(A).speed), (1, Some(1)));
    s.resolve();
    assert_eq!(s.game.player(A).speed, Some(2));
    // Only once each turn.
    s.cast(A, "Drain").resolve();
    assert!(s.stack().is_empty());
    // And only in their own turn.
    s.to_turn(B, PrecombatMain).cast(A, "Drain").resolve();
    assert!(s.stack().is_empty());
    for speed in [3, 4] {
        s.to_turn(A, PrecombatMain).cast(A, "Drain").resolve().resolve();
        assert_eq!(s.game.player(A).speed, Some(speed));
        s.to_turn(B, PrecombatMain);
    }
    assert_eq!(pt(&s, "Walking Sarcophagus"), (3, 3));
    s.to_turn(A, PrecombatMain).cast(A, "Drain").resolve();
    assert!(s.stack().is_empty(), "4 is the most");
    assert_eq!(s.game.observe(B).players[0].speed, Some(4));
}
// Once a player has speed, they don't need the permanent any more, and what loses life in one event
// counts once. [CR 702.179d]
#[test]
fn speed_stays() {
    let s = scene().battlefield(A, "Walking Sarcophagus; Memnite").hand(A, "Kill");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Kill", "Walking Sarcophagus").resolve();
    assert_eq!(s.game.player(A).speed, Some(1));
    s.attack(&["Memnite"]).to(CombatDamage).resolve();
    assert_eq!(s.game.player(A).speed, Some(2));
}
// "If a player has no speed and they are instructed to increase their speed by a certain value,
// their speed becomes that value." [CR 702.179c]
#[test]
fn increasing_no_speed() {
    let mut s = scene().hand(A, "2 Nitro").start(A, PrecombatMain);
    s.cast(A, "Nitro").resolve();
    assert_eq!(s.game.player(A).speed, Some(2));
    s.cast(A, "Nitro").resolve();
    assert_eq!(s.game.player(A).speed, Some(4));
}
// Without any, it is 0 for an effect that refers to it. [CR 702.179f]
#[test]
fn momentum_breaker() {
    let s = scene().hand(A, "Momentum Breaker").hand(B, "Forest").battlefield(A, "4 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Momentum Breaker").resolve().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Forest"], "nothing to sacrifice");
    s.activate("Momentum Breaker").pay().resolve();
    assert_eq!(s.life(A), 21);
    let define = r#"[(name: "Gauge", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(effects: [GainLife(who: You, amount: Sum([N(1), Speed(You)]))])])]"#;
    let mut s = Scenario::new().define(define).hand(A, "Gauge").start(A, PrecombatMain);
    s.cast(A, "Gauge").resolve();
    assert_eq!(s.life(A), 21);
}
// "As long as your speed is 4, this object has '[Ability]'", in whatever zone that works.
// [CR 702.178a, 702.178b]
#[test]
fn max_speed() {
    let s = scene().battlefield(A, "Endrider Catalyzer; 3 Forest").graveyard(A, "Loxodon Surveyor");
    let mut s = s.hand(A, "2 Nitro").start(A, PrecombatMain);
    let can = |s: &Play| {
        ["Endrider Catalyzer", "Loxodon Surveyor"].map(|n| {
            let is = |c: &Choice| matches!(c, Choice::Activate { obj, .. } if s.name(*obj) == n);
            s.options().iter().any(is)
        })
    };
    s.cast(A, "Nitro").resolve();
    assert_eq!((s.game.player(A).speed, can(&s)), (Some(3), [false; 2]));
    s.cast(A, "Nitro").resolve();
    // More than 4 isn't max speed; no card brings anyone there.
    assert_eq!((s.game.player(A).speed, can(&s)), (Some(5), [false; 2]));
    let s = scene().battlefield(A, "Endrider Catalyzer; 3 Forest").graveyard(A, "Loxodon Surveyor");
    let mut s = s.hand(A, "Nitro; Drain").start(A, PrecombatMain);
    s.cast(A, "Nitro").resolve().cast(A, "Drain").resolve().resolve();
    assert_eq!((s.game.player(A).speed, can(&s)), (Some(4), [true; 2]));
    s.activate("Loxodon Surveyor").pay().resolve();
    assert_eq!((hand(&s, A), s.names(A, Zone::Exile).len()), (1, 1));
}

// ---- Infinity ----

// "As long as this permanent is harnessed, it has [ability]." [CR 702.186a, 702.186b]
#[test]
fn the_mind_stone() {
    let s = scene().battlefield(A, "The Mind Stone; 6 Plains; Memnite").start(A, PrecombatMain);
    let mut s = s;
    s.to(End);
    assert!(s.stack().is_empty());
    s.to_turn(A, PrecombatMain).activate("The Mind Stone").pay().resolve();
    let before = s.permanent("Memnite");
    s.to(End).target(&["Memnite"]).resolve();
    assert_ne!(s.permanent("Memnite"), before);
}

// ---- Firebending ----

// "Whenever this creature attacks, add N {R}. Until end of combat, you don't lose this mana as
// steps and phases end." [CR 702.189a, 702.189b, 106.4]
#[test]
fn firebending() {
    let s = scene().battlefield(A, "Mai and Zuko; Fire Lord; Forest").start(A, BeginCombat);
    let mut s = s;
    let mana = |s: &Play| s.game.player(A).mana.len();
    s.attack(&["Mai and Zuko"]);
    // It is no mana ability.
    assert_eq!((s.stack().len(), mana(&s)), (1, 0));
    s.resolve();
    assert_eq!((mana(&s), s.life(A)), (3, 20));
    s.resolve();
    assert_eq!(s.life(A), 21, "whenever you firebend");
    // Other mana is lost as usual.
    s.activate("Forest");
    assert_eq!(mana(&s), 4);
    for step in [DeclareBlockers, CombatDamage, EndCombat] {
        s.to(step);
        assert_eq!(mana(&s), 3, "{step:?}");
    }
    s.to(PostcombatMain);
    assert_eq!(mana(&s), 0);
}

// ---- Sneak ----

// "Any time you could cast an instant during your declare blockers step", returning an unblocked
// creature. [CR 702.190a]
#[test]
fn sneaking_a_sorcery() {
    let s = scene().hand(A, "Donatello's Technique").battlefield(A, "Memnite; Gray Ogre; Island");
    let mut s = s.battlefield(B, "Hill Giant").start(A, BeginCombat);
    s.attack(&["Memnite", "Gray Ogre"]);
    assert!(!s.offers("Donatello's Technique"));
    s.block(&[("Hill Giant", "Gray Ogre")]);
    assert!(s.offers("Donatello's Technique"));
    // Only Memnite is unblocked.
    s.cast(A, "Donatello's Technique");
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    s.resolve();
    assert_eq!(hand(&s, A), 3);
    s.to(CombatDamage);
    assert!(!s.offers("Donatello's Technique"));
}
// Not without an unblocked creature, nor in another player's turn, nor for an instant.
// [CR 702.190a]
#[test]
fn when_sneaking_is_impossible() {
    let s = scene().hand(A, "Donatello's Technique").battlefield(A, "Memnite; Island");
    let mut s = s.battlefield(B, "Hill Giant").start(A, BeginCombat);
    s.attack(&["Memnite"]).block(&[("Hill Giant", "Memnite")]);
    assert!(!s.offers("Donatello's Technique"));
    let s = scene().hand(A, "Jennika's Technique").battlefield(A, "Memnite; Mountain");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Memnite"]);
    assert!(!s.offers("Jennika's Technique"));
    s.block(&[]).priority(A);
    assert!(s.offers("Jennika's Technique"));
}
// What the modes cost is added to the sneak cost, the only one it can be cast for then.
// [CR 702.190a, 601.2b, 700.2h]
#[test]
fn sneaking_a_spell_with_modes() {
    let card = r#"[(name: "Sly Choice", mana_cost: "{9}", types: [Sorcery], abilities: [
        Named(word: Sneak, cost: [Mana("{U}")]),
        Spell(modes: (min: 1, max: 2, options: [
            (cost: [Mana("{1}")], effects: [GainLife(who: You, amount: N(1))]),
            (cost: [Mana("{2}")], effects: [GainLife(who: You, amount: N(5))]),
        ])),
    ])]"#;
    let s = Scenario::new().define(card).hand(A, "Sly Choice").battlefield(A, "Memnite; 2 Island");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Memnite"]).block(&[]).priority(A);
    s.begin_cast(A, "Sly Choice");
    // Two Islands are enough for the first mode only.
    assert_eq!(s.options(), [Choice::Mode(0)]);
    s.choose(Choice::Mode(0)).pay().resolve();
    assert_eq!(s.life(A), 21);
}
// "A permanent spell whose sneak cost was paid enters the battlefield tapped and attacking", what
// the returned creature was attacking. [CR 702.190b]
#[test]
fn leonardo() {
    let s = scene().hand(A, "Leonardo, Big Brother").battlefield(A, "Memnite; Gray Ogre; Plains");
    let s = s.battlefield(B, "Walker");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("Memnite", "Walker"), ("Gray Ogre", "B")]);
    s.to(DeclareBlockers)
        .priority(A)
        .begin_cast(A, "Leonardo, Big Brother")
        .pay()
        .select(&["Memnite"]);
    s.resolve();
    assert!(s.tapped("Leonardo, Big Brother"));
    let jace = s.permanent("Walker");
    let leo = s.permanent("Leonardo, Big Brother");
    let fight = s.game.observe(A).combat;
    assert_eq!(fight.iter().find(|a| a.obj == leo).unwrap().target, Some(jace.into()));
}
// Cast as usual, it enters as usual. [CR 702.190b]
#[test]
fn leonardo_without_sneaking() {
    let s = scene().hand(A, "Leonardo, Big Brother").battlefield(A, "3 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Leonardo, Big Brother").resolve();
    assert!(!s.tapped("Leonardo, Big Brother"));
}

// ---- Increment ----

// Greater than its power or its toughness. [CR 702.191a]
#[test]
fn increment() {
    // A 3/4.
    for (spell, size) in [("Gray Ogre", 3), ("Hill Giant", 4), ("Craw Wurm", 4)] {
        let s = scene().battlefield(A, "Hungry Graffalon; 3 Mountain; 3 Forest");
        let mut s = s.hand(A, spell).start(A, PrecombatMain);
        s.cast(A, spell);
        assert_eq!(s.stack().len(), if size == 4 { 2 } else { 1 }, "{spell}");
        s.resolve();
        assert_eq!(pt(&s, "Hungry Graffalon").0, size, "{spell}");
    }
}
// Each instance triggers separately. The condition is checked again as each resolves: a 1/1 for
// which two mana were spent is a 2/2 after the first. [CR 702.191b, 603.4]
#[test]
fn two_instances_of_increment() {
    let define = r#"[(name: "Twice", types: [Creature], power: 1, toughness: 1, abilities: [
        Keyword(Increment), Keyword(Increment)])]"#;
    for (spell, size) in [("Goblin Piker", 2), ("Gray Ogre", 3)] {
        let s = Scenario::new().define(define).battlefield(A, "Twice; 3 Mountain").hand(A, spell);
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, spell);
        assert_eq!(s.stack().len(), 3);
        s.resolve().resolve();
        assert_eq!(pt(&s, "Twice"), (size, size), "{spell}");
    }
}

// ---- Paradigm ----

// "At the beginning of each of your precombat main phases for the rest of the game, create a copy
// of this object in exile. You may cast the copy without paying its mana cost", and "exile this
// spell". [CR 702.192a]
#[test]
fn paradigm() {
    let s = scene().hand(A, "2 Germination Practicum").battlefield(A, "5 Forest; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Germination Practicum").resolve();
    assert_eq!((pt(&s, "Memnite"), s.names(A, Zone::Exile).len()), ((3, 3), 1));
    s.to_turn(B, PrecombatMain);
    assert!(s.stack().is_empty());
    for size in [5, 7] {
        s.to_turn(A, PrecombatMain);
        s.pass().pass().expects(A, Reason::CastNow).select(&["Germination Practicum"]);
        assert_eq!(s.stack(), ["Germination Practicum"]);
        s.resolve();
        assert_eq!(pt(&s, "Memnite"), (size, size));
        // The copy doesn't stay, and as it isn't the first, it changes nothing for later.
        assert_eq!(s.names(A, Zone::Exile).len(), 1);
        s.to_turn(B, PrecombatMain);
    }
    // They need not cast it.
    s.to_turn(A, PrecombatMain).pass().pass().select(&[]);
    assert_eq!((pt(&s, "Memnite").0, s.names(A, Zone::Exile).len()), (7, 1));
    // The second card is exiled, but there is still only one ability.
    s.cast(A, "Germination Practicum").resolve();
    assert_eq!(s.names(A, Zone::Exile).len(), 2);
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    assert_eq!(s.stack().len(), 1);
}
// One that was countered hasn't resolved. A copy of the spell that resolves first is the first.
// [CR 702.192a]
#[test]
fn the_first_to_resolve() {
    let s = scene().hand(A, "2 Free Lesson; Nope; Copycat").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Free Lesson").cast_at(A, "Nope", "Free Lesson").resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 2);
    s.cast(A, "Free Lesson").cast_at(A, "Copycat", "Free Lesson").resolve().resolve();
    s.resolve();
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    assert_eq!(s.stack().len(), 1);
    s.pass().pass().select(&["Free Lesson"]).resolve();
    assert_eq!(s.life(A), 23);
}

// ---- Power-up ----

// Reduced by its mana cost if it entered this turn, and only once. [CR 702.193a, 702.193b]
#[test]
fn power_up() {
    let s = scene().hand(A, "Volcanic Villain").battlefield(A, "6 Mountain; Marvel Boy, Noh-Varr");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Volcanic Villain").resolve().resolve();
    // {5}{R} less {2}{R} is {3}: with three Mountains left, that is just enough.
    s.activate("Volcanic Villain").pay();
    // Marvel Boy sees it.
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!((pt(&s, "Volcanic Villain"), pt(&s, "Marvel Boy, Noh-Varr")), ((5, 4), (3, 3)));
    s.to_turn(A, PrecombatMain);
    assert!(!s.can_activate("Volcanic Villain"));
}
// [CR 702.193a]
#[test]
fn power_up_later() {
    for (lands, able) in [("5 Mountain", false), ("6 Mountain", true)] {
        let s = scene().battlefield(A, "Volcanic Villain").battlefield(A, lands);
        assert_eq!(s.start(A, PrecombatMain).can_activate("Volcanic Villain"), able);
    }
}

// ---- Teamwork ----

// "You may tap any number of creatures you control with total power N or more", also those that
// came just now. [CR 702.194a, 702.194b]
#[test]
fn teamwork() {
    for used in [true, false] {
        let s = scene().hand(A, "Beast Mode").battlefield(A, "2 Forest; Memnite (sick)");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Beast Mode");
        s.expects(A, Reason::OptionalCosts).optional(used).target(&["Memnite"]).pay();
        if used {
            s.select(&["Memnite"]).pay();
        }
        s.resolve();
        assert_eq!((s.tapped("Memnite"), pt(&s, "Memnite").0), (used, if used { 4 } else { 3 }));
    }
}
// Its targets depend on whether teamwork was used. [CR 702.194c, 601.2c]
#[test]
fn cruel_alliance() {
    let on = "3 Swamp; Gray Ogre";
    let mut s = scene().hand(A, "Cruel Alliance").battlefield(A, on);
    s = s.battlefield(B, "Memnite; Craw Wurm");
    let start = s.start(A, PrecombatMain);
    let mut s = start.clone();
    s.begin_cast(A, "Cruel Alliance").optional(false);
    assert_eq!(s.candidates(), ["Gray Ogre", "Memnite"]);
    s.target(&["Memnite"]).pay().resolve();
    assert_eq!((s.names(B, Zone::Exile), s.life(A)), (vec!["Memnite".to_string()], 20));
    let mut s = start;
    s.begin_cast(A, "Cruel Alliance").optional(true);
    assert_eq!(s.candidates(), ["Gray Ogre", "Memnite", "Craw Wurm"]);
    s.target(&["Craw Wurm"]).pay().select(&["Gray Ogre"]).pay().resolve();
    assert_eq!((s.names(B, Zone::Exile), s.life(A)), (vec!["Craw Wurm".to_string()], 23));
}

// ---- Beam me up ----

// From a graveyard, returning a creature; then the card is exiled. [CR 702.196a]
#[test]
fn beam_me_up() {
    let s = scene().graveyard(A, "Open Communications").battlefield(A, "3 Island; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Open Communications");
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    s.resolve();
    assert_eq!((hand(&s, A), s.names(A, Zone::Exile).len()), (2, 1));
    let s = scene().graveyard(A, "Open Communications").battlefield(A, "3 Island");
    assert!(!s.start(A, PrecombatMain).offers("Open Communications"));
    // However it leaves the stack.
    let s = scene().graveyard(A, "Open Communications").battlefield(A, "3 Island; Memnite");
    let mut s = s.hand(A, "Nope").start(A, PrecombatMain);
    s.cast(A, "Open Communications").cast_at(A, "Nope", "Open Communications").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Open Communications"]);
}
// [CR 702.196b]
#[test]
fn what_cant_be_beamed_up() {
    let on = "3 Island; Memnite; Marooned (on Memnite)";
    let s = scene().graveyard(A, "Open Communications").battlefield(A, on);
    assert!(!s.start(A, PrecombatMain).offers("Open Communications"));
}

// ---- Gift ----

// "As an additional cost to cast this spell, you may choose an opponent", and "when this permanent
// enters, if its gift cost was paid, [the chosen player draws a card]".
// [CR 702.174a, 702.174b, 702.174e, 702.174k]
#[test]
fn scrapshooter() {
    for promised in [true, false] {
        let s = scene().hand(A, "Scrapshooter").battlefield(A, "3 Forest; Jolly Gerbils");
        let mut s = s.battlefield(B, "Alpha Myr").start(A, PrecombatMain);
        s.begin_cast(A, "Scrapshooter").optional(promised).pay();
        s.pass().pass();
        if promised {
            s.expects(A, Reason::TriggerOrder);
            s.trigger("Scrapshooter").target(&["Alpha Myr"]);
            while !s.stack().is_empty() {
                s.resolve();
            }
        }
        // "Whenever you give a gift, draw a card." [CR 702.174c]
        let n = usize::from(promised);
        assert_eq!((hand(&s, A), hand(&s, B)), (n, n));
        assert_eq!(s.names(B, Zone::Graveyard).len(), n);
    }
}
// On an instant or sorcery, the gift comes before anything else, and the number of targets depends
// on it. [CR 702.174b, 702.174j, 702.174m]
#[test]
fn wear_down() {
    let on = "2 Memnite; Alpha Myr";
    let s = scene().hand(A, "Wear Down; Nope").battlefield(A, "2 Forest").battlefield(B, on);
    let start = s.start(A, PrecombatMain);
    let mut s = start.clone();
    s.begin_cast(A, "Wear Down").optional(true).target(&["Memnite#1", "Memnite#2"]).pay();
    let mut countered = s.clone();
    s.resolve();
    assert_eq!((s.names(B, Zone::Graveyard).len(), hand(&s, B)), (2, 1));
    countered.cast_at(A, "Nope", "Wear Down").resolve();
    assert_eq!(hand(&countered, B), 0);
    let mut s = start;
    s.begin_cast(A, "Wear Down").optional(false).target(&["Alpha Myr"]).pay().resolve();
    assert_eq!((s.names(B, Zone::Graveyard).len(), hand(&s, B)), (1, 0));
}
// Food, a tapped Fish, a Treasure, and an Octopus. [CR 702.174d, 702.174f, 702.174h, 702.174i]
#[test]
fn tokens_as_gifts() {
    let gift = |card: &str, targets: &[&str], lands: &str| {
        let s = scene().hand(A, card).battlefield(A, "Gray Ogre").battlefield(A, lands);
        let mut s = s.battlefield(B, "Memnite").start(A, PrecombatMain);
        s.begin_cast(A, card).optional(true);
        for t in targets {
            s.target(&[*t]);
        }
        s.pay().resolve();
        if !s.stack().is_empty() {
            s.resolve();
        }
        s
    };
    let s = gift("Crumb and Get It", &["Gray Ogre"], "Plains");
    assert_eq!(controller(&s, "Food Token"), B);
    assert!(has(&s, "Gray Ogre", Keyword::Indestructible));
    let s = gift("Longstalk Brawl", &["Gray Ogre", "Memnite"], "Forest");
    let fish = s.permanent("Fish Token");
    assert!(s.tapped("Fish Token") && controller(&s, "Fish Token") == B);
    let c = s.game.chars(fish);
    assert_eq!(
        (c.power, c.toughness, c.colors),
        (Some(1), Some(1), [Color::Blue].into_iter().collect())
    );
    assert_eq!(pt(&s, "Gray Ogre"), (3, 3));
    let s = gift("Blooming Blast", &["Memnite"], "2 Mountain");
    assert_eq!((controller(&s, "Treasure Token"), s.life(B)), (B, 17));
    let s = gift("Octomancer", &[], "3 Forest; 2 Island");
    assert_eq!((controller(&s, "Octopus Token"), pt(&s, "Octopus Token")), (B, (8, 8)));
}
// "The chosen player takes an extra turn after this one." [CR 702.174g]
#[test]
fn perch_protection() {
    let s =
        scene().hand(A, "Perch Protection").battlefield(A, "6 Plains; Memnite").hand(B, "Drain");
    let mut s = s.start(B, PrecombatMain);
    s.priority(A).begin_cast(A, "Perch Protection").optional(true).pay().resolve();
    // The Birds phase out, too.
    assert!(s.game.observe(A).battlefield.is_empty());
    s.cast(B, "Drain").resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Exile).len()), (20, 1));
    // B again, and not A.
    s.to(End).pass().pass().to(PrecombatMain);
    assert_eq!(s.game.turn().active, B);
    s.to_turn(A, PrecombatMain);
    assert_eq!(s.game.observe(A).battlefield.len(), 11);
}
// Colored mana in the mana cost beyond that of the same color takes off generic mana.
// [CR 702.193b, 118.7c]
#[test]
fn colored_mana_reduces_generic() {
    let define = r#"[(name: "Sprout", mana_cost: "{G}{G}", types: [Creature], power: 1,
        toughness: 1, abilities: [Named(word: PowerUp, ability: Activated(
            cost: [Mana("{3}{G}")], body: (effects: [GainLife(who: You, amount: N(1))])))])]"#;
    // {3}{G} less {G}{G} is {2}.
    for (lands, able) in [("4 Forest", true), ("3 Forest", false)] {
        let s = Scenario::new().define(define).battlefield(A, lands).hand(A, "Sprout");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Sprout").resolve();
        assert_eq!(s.can_activate("Sprout"), able);
    }
}
// "It also triggers whenever an instant or sorcery spell that player controls whose gift cost was
// paid resolves." [CR 702.174c]
#[test]
fn giving_a_gift_with_an_instant() {
    for promised in [true, false] {
        let s = scene().hand(A, "Crumb and Get It").battlefield(A, "Plains; Jolly Gerbils");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Crumb and Get It").optional(promised).target(&["Jolly Gerbils"]).pay();
        assert_eq!(s.stack().len(), 1, "not before it resolves");
        s.resolve();
        assert_eq!(s.stack().len(), usize::from(promised));
    }
}
