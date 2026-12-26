//! Replacing the mana that is made and the number of cards drawn; what mana does to what it is
//! spent on; the game being a draw. CR 104.4c, 106.6, 106.12b, 121.2a, 121.6c, 121.8.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{card::Keyword, state::GameResult, types::ManaType::*};

const CARDS: &str = r#"[
  (name: "Riddle", types: [Enchantment], abilities: [
    Replace(would: DrawCards(who: You, at_least: 1),
            does: [Amount(Sum([TriggeringAmount, N(1)]))])]),
  (name: "Sphere", types: [Artifact], abilities: [
    Replace(would: Mana(from: [Type(Land)], at_least: 2), does: [ManaOf(of: These([Colorless]))])]),
  (name: "Three", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Draw(who: You, count: N(3))])]),
  (name: "Rider", types: [Artifact], abilities: [
    Activated(cost: [Tap], body: (effects: [AddManaOf(choices: These([Red]), when_spent: (
      on: Cast([]), body: (effects: [GainLife(who: You, amount: N(1))])))]))]),
  (name: "Free Beast", mana_cost: "{0}", types: [Creature], power: 2, toughness: 2),
  (name: "Mourner", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Type(Creature)], from: Battlefield, to: Graveyard),
            does: [Also([Draw(who: You)])])]),
  (name: "Feast", mana_cost: "{0}", types: [Instant], abilities: [
    AdditionalCost([Sacrifice(what: [Type(Creature)]), Discard(what: [Type(Artifact)])]),
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Altar", types: [Artifact], abilities: [
    Activated(cost: [Mana("{1}"), Sacrifice(what: [Type(Creature)])],
              body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))])]),
]"#;

fn scene(mine: [&str; 2], theirs: [&str; 2]) -> Play {
    Scenario::new()
        .define(CARDS)
        .battlefield(A, mine[0])
        .hand(A, mine[1])
        .library(A, "8 Forest")
        .battlefield(B, theirs[0])
        .hand(B, theirs[1])
        .library(B, "8 Forest")
        .start(A, PrecombatMain)
}

// ---- Mana ----

// The mana is made while the ability resolves, and there is twice as much of it. Two such
// effects multiply. [CR 106.12b, 616.1f]
#[test]
fn twice_as_much_mana() {
    let mut s = scene(["Mana Reflection; Forest; Sol Ring", ""], ["Forest", ""]);
    s.activate("Forest");
    assert_eq!(s.mana(A), [Green; 2]);
    s.activate("Sol Ring");
    assert_eq!(s.mana(A).len(), 6);
    s.priority(B).activate("B's Forest");
    assert_eq!(s.mana(B), [Green], "only its controller's mana");
    let mut s = scene(["Mana Reflection; Nyxbloom Ancient; Forest", ""], ["", ""]);
    s.activate("Forest").answer(Answer::Choose(0));
    assert_eq!(s.mana(A), [Green; 6]);
}

// Mana that isn't from tapping a permanent for mana stays as it is: that of a triggered mana
// ability, and that of an ability without the tap symbol. [CR 106.12, 106.12a, 106.12b]
#[test]
fn only_tapping_for_mana() {
    let mut s = scene(["Mana Reflection; 2 Forest", "Wild Growth"], ["", ""]);
    s.cast(A, "Wild Growth").target(&["Forest#2"]).activate("Forest").pay().resolve();
    assert_eq!(s.mana(A), [Green], "one left");
    s.activate("Forest#2");
    assert_eq!(s.mana(A).len(), 4, "two and one more");
    let mut s = scene(["Mana Reflection; Food Chain; Free Beast", ""], ["", ""]);
    s.activate("Food Chain").choose(Choice::Mana(Green));
    assert_eq!(s.mana(A), [Green]);
}

// More can be cast with it, and this is known before the lands are tapped. [CR 106.12b, 601.2g]
#[test]
fn casting_with_more_mana() {
    let mut s = scene(["Mana Reflection; 3 Forest", "Craw Wurm"], ["", ""]);
    assert!(s.offers("Craw Wurm"));
    s.cast(A, "Craw Wurm").pay().resolve();
    assert_eq!(s.names(A, Zone::Battlefield).last().unwrap(), "Craw Wurm");
}

// "{B} instead of any other type and amount." [CR 106.12b]
#[test]
fn contamination() {
    let mut s = scene(["Contamination; Snow-Covered Forest; Sol Ring", ""], ["Mountain", ""]);
    s.activate("Snow-Covered Forest");
    assert_eq!(s.mana(A), [Black]);
    s.activate("Sol Ring");
    assert_eq!(s.mana(A), [Black, Colorless, Colorless], "that is no land");
    s.priority(B).activate("B's Mountain");
    assert_eq!(s.mana(B), [Black]);
}

// The controller of the mana ability chooses the order: twice one {B}, or one {B} for the
// doubled mana. [CR 106.12b, 616.1]
#[test]
fn contamination_and_mana_reflection() {
    for (first, count) in [("Contamination", 2), ("Mana Reflection", 1)] {
        let mut s = scene(["Contamination; Mana Reflection; Forest", ""], ["", ""]);
        s.activate("Forest").replace(A, first);
        assert_eq!(s.mana(A), vec![Black; count], "{first}");
    }
}

// Only for lands tapped for that much. [CR 106.12b]
#[test]
fn a_specific_amount() {
    let mut s = scene(["Sphere; Forest; Mana Reflection", ""], ["Forest", ""]);
    s.priority(B).activate("B's Forest");
    assert_eq!(s.mana(B), [Green]);
    // Only once it is doubled.
    s.priority(A).activate("Forest");
    assert_eq!(s.mana(A), [Colorless; 2]);
}

// Until end of turn, and each land has the color its controller chooses. [CR 106.12b, 614.12a]
#[test]
fn mana_of_another_type() {
    let mut s = scene(["Deep Water; Island; Mountain", ""], ["Forest", ""]);
    s.activate("Deep Water").pay().resolve();
    s.activate("Mountain");
    assert_eq!(s.mana(A), [Blue]);
    s.to_turn(A, PrecombatMain);
    s.activate("Mountain");
    assert_eq!(s.mana(A), [Red]);
    let mut s = scene(["Pulse of Llanowar; Mountain; Mutavault", ""], ["", ""]);
    s.activate_nth("Mutavault", 1);
    assert_eq!(s.mana(A), [Colorless], "not basic");
    s.activate("Mountain").word(A, "white");
    assert_eq!(s.mana(A), [Colorless, White]);
}

// What triggers on the mana spent does so for each. [CR 106.6a, 106.6]
#[test]
fn riders_on_replaced_mana() {
    let mut s = scene(["Mana Reflection; Rider; Mountain", "Gray Ogre"], ["", ""]);
    s.activate("Rider");
    s.cast(A, "Gray Ogre").pay();
    assert_eq!(s.stack().len(), 3, "the spell and two triggered abilities");
}

// ---- What mana does to what it is spent on ----

// [CR 106.6, 607.2d]
#[test]
fn cavern_of_souls() {
    let mut s =
        scene(["Swamp; Mountain", "Cavern of Souls; Goblin Piker; Gray Ogre"], ["", "2 Zap"]);
    s.play_land(A, "Cavern of Souls").word(A, "Goblin");
    s.activate_nth("Cavern of Souls", 1).choose(Choice::Mana(Red));
    s.activate("Mountain");
    assert!(s.offers("Goblin Piker"));
    s.begin_cast(A, "Goblin Piker").spend();
    s.cast_at(B, "Zap", "Goblin Piker").resolve();
    assert_eq!(s.stack(), ["Goblin Piker"], "it can't be countered");
    s.resolve();
    assert!(s.names(A, Zone::Battlefield).contains(&"Goblin Piker".into()));
}
// Not for a creature spell of another type, nor for anything else. [CR 106.6]
#[test]
fn cavern_of_souls_is_only_for_the_chosen_type() {
    let mut s = scene(["Forest", "Cavern of Souls; Gray Ogre; Runeclaw Bear"], ["", ""]);
    s.play_land(A, "Cavern of Souls").word(A, "Ogre");
    s.activate_nth("Cavern of Souls", 1).choose(Choice::Mana(Green));
    s.activate("Forest");
    assert!(!s.offers("Runeclaw Bear"));
}

// It lasts as long as the permanent does, and only if that mana was spent. [CR 106.6, 400.7a]
#[test]
fn hall_of_the_bandit_lord() {
    for (name, haste) in [("Hall of the Bandit Lord", true), ("Mountain", false)] {
        let field = format!("{name}; 3 Mountain");
        let mut s = scene([&field, "Gray Ogre"], ["", ""]);
        let life = s.life(A);
        s.activate(name).activate("Mountain#2").activate("Mountain#3");
        s.begin_cast(A, "Gray Ogre").spend().resolve();
        assert_eq!(life - s.life(A), if haste { 3 } else { 0 });
        let has = |s: &Play| s.game.chars(s.permanent("Gray Ogre")).has(Keyword::Haste);
        assert_eq!(has(&s), haste);
        s.to_turn(A, PrecombatMain);
        assert_eq!(has(&s), haste);
    }
}
// For a turn only, and for each creature spell. [CR 106.6]
#[test]
fn generator_servant() {
    let mut s = scene(["Generator Servant", "Memnite; Runeclaw Bear; Sol Ring"], ["", ""]);
    s.activate("Generator Servant");
    assert_eq!(s.mana(A), [Colorless; 2]);
    s.begin_cast(A, "Sol Ring").spend().resolve();
    s.cast(A, "Memnite").resolve();
    assert!(!s.game.chars(s.permanent("Memnite")).has(Keyword::Haste), "nothing was spent on it");
}
// [CR 106.6]
#[test]
fn boseiju() {
    let mut s = scene(["Boseiju, Who Shelters All; 2 Swamp", "2 Night's Whisper"], ["", "2 Zap"]);
    s.activate("Boseiju, Who Shelters All").activate("Swamp");
    s.begin_cast(A, "Night's Whisper").spend();
    s.cast_at(B, "Zap", "Night's Whisper").resolve();
    assert_eq!(s.stack(), ["Night's Whisper"]);
}

// ---- Draws ----

// The number of cards first, then the single draws. [CR 121.2a, 616.1g]
#[test]
fn drawing_more_cards() {
    let mut s = scene(["Riddle; Thought Reflection", "Three"], ["", ""]);
    s.cast_and_resolve(A, "Three");
    assert_eq!(s.names(A, Zone::Hand).len(), 8, "(3 + 1) * 2");
}
// The draw in the draw step is one of these too. [CR 121.2a, 504.1]
#[test]
fn drawing_more_in_the_draw_step() {
    let mut s = scene(["Riddle", ""], ["", ""]);
    s.to_turn(B, PrecombatMain);
    assert_eq!(s.names(B, Zone::Hand).len(), 1);
    s.to_turn(A, PrecombatMain);
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
}
// [CR 121.2a, 616.1]
#[test]
fn alms_collector() {
    let mut s = scene(["", "Three"], ["Alms Collector", ""]);
    s.cast_and_resolve(A, "Three");
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (1, 1));
    // Not for a single card.
    let mut s = scene(["Swamp", "Night's Whisper"], ["Alms Collector", ""]);
    s.to_turn(A, PrecombatMain);
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (2, 1));
    // Thought Reflection sees the one draw that is left.
    let mut s = scene(["Thought Reflection", "Three"], ["Alms Collector", ""]);
    s.cast_and_resolve(A, "Three");
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (2, 1));
}

// [CR 121.6c, 614.11b]
#[test]
fn sindbad() {
    let start = |field: &str, top: &str| {
        let field = format!("Sindbad; {field}");
        let mut s = Scenario::new()
            .battlefield(A, &field)
            .library(A, &format!("{top}; 5 Gray Ogre"))
            .start(A, PrecombatMain);
        s.activate("Sindbad").pass().pass();
        s
    };
    let s = start("", "Forest");
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
    let s = start("", "Shock");
    assert!(s.names(A, Zone::Hand).is_empty());
    assert_eq!(s.names(A, Zone::Graveyard), ["Shock"]);
    // Another draw instead isn't this one, so nothing is discarded.
    let s = start("Thought Reflection", "2 Shock");
    assert_eq!(s.names(A, Zone::Hand), ["Shock", "Shock"]);
    // Nor is there anything if nothing is drawn.
    let mut s = start("Obstinate Familiar", "Shock");
    s.yes_no(A, Reason::May, true);
    assert!(s.names(A, Zone::Hand).is_empty() && s.names(A, Zone::Graveyard).is_empty());
}

// Damage that is replaced by cards: they are drawn one at a time after the rest of the damage.
// [CR 121.7, 615.5]
#[test]
fn draws_come_after_the_rest_of_the_event() {
    let mut s = scene(["Swans of Bryn Argoll; Memnite; 2 Mountain", "Pyroclasm"], ["", ""]);
    s.cast_and_resolve(A, "Pyroclasm");
    let order: Vec<_> = (s.batches().flatten())
        .filter_map(|e| match e {
            Event::Damage { amount, .. } => Some(*amount as i32),
            Event::Draw { .. } => Some(-1),
            _ => None,
        })
        .collect();
    assert_eq!(order, [2, -1, -1]);
}

// ---- While something is being cast ----

// The card is face down until the spell has been cast: nobody knows what it is, and it can't pay
// for something that needs a certain card. [CR 121.8]
#[test]
fn a_card_drawn_while_casting() {
    let mut s = Scenario::new()
        .define(CARDS)
        .battlefield(A, "Mourner; Memnite")
        .hand(A, "Feast; Sol Ring; Welding Jar")
        .library(A, "Memnite; 4 Forest")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Feast");
    // Memnite has been sacrificed, so a card has been drawn: another Memnite. It is an artifact
    // card, but can't be discarded as one.
    s.expects(A, Reason::PayCost);
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    assert_eq!(s.candidates(), ["Sol Ring", "Welding Jar"]);
    let seen = s.game.observe(A);
    assert_eq!((seen.players[0].hand_size, seen.players[0].hand.len()), (3, 2));
    s.select(&["Sol Ring"]).expects(A, Reason::Priority);
    let hand = &s.game.observe(A).players[0].hand;
    assert_eq!(hand.iter().map(|o| &*o.chars.name).collect::<Vec<_>>(), ["Welding Jar", "Memnite"]);
    assert!(s.game.observe(B).players[0].hand.is_empty());
}

// One that has to be revealed is only revealed once the spell has been cast. [CR 121.8, 603.11]
#[test]
fn a_card_drawn_and_revealed_while_casting() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Mourner; Memnite; Rowen");
    let s = s.hand(A, "Feast; Sol Ring; Welding Jar").library(A, "5 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Feast").expects(A, Reason::PayCost);
    let card = *s.game.zone(Zone::Hand, A).last().unwrap();
    let known = |s: &Play| s.game.object(card).unwrap().known_by.contains(B);
    assert!(!known(&s));
    s.select(&["Sol Ring"]).expects(A, Reason::Priority);
    assert!(known(&s));
    // Rowen's trigger is put on top of the spell.
    assert_eq!(s.stack(), ["Feast", "Rowen ability"]);
}

// The same for one that may be revealed. [CR 121.8, 121.9, 702.94a]
#[test]
fn a_miracle_drawn_while_casting() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Mourner; Memnite");
    let s = s.hand(A, "Feast; Sol Ring; Welding Jar").library(A, "Vanishment; 4 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Feast").expects(A, Reason::PayCost).select(&["Sol Ring"]);
    s.yes_no(A, Reason::RevealDrawn, true).expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Feast", "Vanishment ability"]);
}

// ---- A draw ----

// [CR 104.4c]
#[test]
fn divine_intervention() {
    let mut s = scene(["8 Plains", "Divine Intervention"], ["", ""]);
    s.cast(A, "Divine Intervention").pay().resolve();
    s.to_turn(A, Upkeep).resolve();
    assert_eq!(s.stack().len(), 0);
    s.to_turn(B, Upkeep).to_turn(A, Upkeep).resolve();
    assert_eq!(s.stack(), ["Divine Intervention ability"]);
    assert_eq!(s.result(), None);
    s.pass().pass();
    assert_eq!(s.result(), Some(&GameResult::Draw));
}
