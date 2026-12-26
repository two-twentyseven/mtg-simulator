//! Rules about single cards, and what few cards do: CR 400.7, 702.158, 702.161, 702.167c, 702.184c,
//! 707.13, 707.14, 729.1a.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    decision::{Kind, Reason},
    keywords::Keyword,
    state::ObjKind,
    types::{CardType, Sector},
};

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "Twin", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Bolt Self", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Pain", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseLife(who: You, amount: N(2))])]),
  (name: "Glow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [PutCounters(kind: "rad", count: N(2), on: You)])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Lasting(what: Target(0), does: [LoseAbilities])])]),
  (name: "Dig Up", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Exile)])], effects: [Move(what: Target(0), to: Graveyard)])]),
  (name: "Rex", mana_cost: "{0}", types: [Creature], subtypes: ["Dinosaur"], power: 5, toughness: 5),
  (name: "Hatchling", mana_cost: "{0}", types: [Creature], subtypes: ["Dinosaur"], power: 2, toughness: 1),
  (name: "Seek", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Search(slot: "it"), Move(what: Slot("it"), to: Hand), Shuffle()])]),
  (name: "Look", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Search(of: Opponents, slot: "it"), Shuffle(who: Opponents)])]),
  (name: "Mine", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Player])], effects: [ControlNextTurn(who: Target(0))])]),
  (name: "Tomb", types: [Land], abilities: [
    Activated(cost: [Tap], body: (effects: [AddMana([Colorless, Colorless])]))]),
  (name: "Double", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Quake", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Damage(to: Each([All([Type(Creature)]), Players]), amount: N(5))])]),
  (name: "Mark", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Note(what: Top(), slot: "it"), Delayed(ability: (
      when: Step(step: End, whose: Players), body: (effects: [Move(what: Slot("it"), to: Exile)])))])]),
  (name: "Cover", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Library)])]),
  (name: "Lift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Mill(who: You)])]),
  (name: "Hull", types: [Artifact], subtypes: ["Spacecraft"], abilities: [Keyword(Station)]),
  (name: "Growth", mana_cost: "{0}", types: [Sorcery], abilities: [
    AdditionalCost([Sacrifice(what: [Type(Creature)], slot: "it")]),
    Spell(targets: [(what: [In(Battlefield)])], effects: [
      Destroy(Target(0)),
      Move(what: Now(Slot("it")), to: Hand),
      Move(what: Now(Target(0)), to: Exile)])]),
  (name: "Jailer", types: [Creature], power: 1, toughness: 1, abilities: [
    Activated(cost: [], body: (targets: [(what: [Type(Creature), Other])], effects: [
      Move(what: Target(0), to: Exile, slot: "jailed"), Link("jailed"), Transform(This)]))],
   other: Back(name: "Open Jail", types: [Artifact], abilities: [
    Activated(cost: [], body: (effects: [Move(what: Linked("jailed"), to: Hand)]))])),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn is_creature(s: &Play, name: &str) -> bool {
    s.game.chars(s.permanent(name)).is(CardType::Creature)
}
fn counters(s: &Play, name: &str) -> u32 {
    s.game.object(s.permanent(name)).unwrap().counters.values().sum()
}
/// The mode with this name, of those Garth One-Eye can still choose.
fn garth(s: &mut Play, name: &str) {
    let all = ["Disenchant", "Braingeyser", "Terror", "Shivan Dragon", "Regrowth", "Black Lotus"];
    s.expects(A, Reason::ChooseWord).mode(all.iter().position(|n| *n == name).unwrap());
}

// ---- Copies of cards by name ----

// The card needn't be in the game. Its copy is cast for what it costs, and if it isn't, it ceases
// to exist. [CR 707.13, 704.5e]
#[test]
fn garth_one_eye() {
    let s = scene().battlefield(A, "Garth One-Eye; 6 Mountain; Hill Giant").hand(A, "Shock");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Garth One-Eye").pass().pass();
    assert_eq!(s.options().len(), 6);
    garth(&mut s, "Shivan Dragon");
    s.expects(A, Reason::CastNow);
    assert_eq!(s.candidates(), ["Shivan Dragon"]);
    s.select(&["Shivan Dragon"]).pay();
    assert_eq!(s.stack(), ["Shivan Dragon"]);
    s.pass().pass();
    // It became a token.
    let dragon = s.permanent("Shivan Dragon");
    assert!(matches!(s.game.object(dragon).unwrap().kind, ObjKind::Token(_)));
    assert!(s.tapped("Mountain") && s.tapped("Mountain#6"));
}
// Each name once, for this one Garth. [CR 707.13, 607.2d]
#[test]
fn garth_chooses_each_name_once() {
    let s = scene().battlefield(A, "Garth One-Eye").library(A, "9 Swamp").library(B, "9 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Garth One-Eye").pass().pass();
    garth(&mut s, "Black Lotus");
    // Not cast, so it is gone.
    s.select(&[]).expects(A, Reason::Priority);
    assert!(s.game.observe(A).players[0].sideboard.is_empty());
    s.to_turn(A, PrecombatMain).activate("Garth One-Eye").pass().pass();
    assert_eq!(s.options().len(), 5);
    assert!(!s.options().contains(&Choice::Mode(5)));
    // Without the mana for it, it can't be cast.
    garth(&mut s, "Shivan Dragon");
    s.expects(A, Reason::Priority);
}
// The card is noted as it was in the graveyard. A copy is cast for nothing, and the creature is
// exiled instead of leaving in another way. [CR 707.14]
#[test]
fn magar_of_the_magic_strings() {
    let s = scene()
        .battlefield(A, "Magar of the Magic Strings; 2 Mountain; Swamp")
        .graveyard(A, "Divination");
    let s = s.hand(A, "Kill").library(A, "9 Swamp").library(B, "9 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Magar of the Magic Strings").target(&["Divination"]).pay().pass().pass();
    let puppet = *s.game.battlefield().last().unwrap();
    let c = s.game.chars(puppet);
    assert_eq!((&*c.name, c.power, c.toughness), ("", Some(3), Some(3)));
    // Everybody has seen which card it is.
    assert!(s.game.observe(B).battlefield.iter().any(|o| o.face.is_some()));
    s.to_turn(A, DeclareAttackers).answer(Answer::Attack(vec![(puppet, B.into())]));
    s.block(&[]).pass().pass();
    assert_eq!(s.life(B), 17);
    s.pass().pass().yes_no(A, Reason::May, true);
    s.select(&["Divination"]);
    assert_eq!(s.stack(), ["Divination"]);
    let hand = s.names(A, Zone::Hand).len();
    s.pass().pass();
    assert_eq!(s.names(A, Zone::Hand).len(), hand + 2);
    s.begin_cast(A, "Kill").answer(Answer::Select(vec![puppet.into()])).pay().pass().pass();
    assert_eq!(s.names(A, Zone::Exile), ["Divination"]);
}

// ---- Sectors ----

/// The sector chosen for the creature that is asked about.
fn assign(s: &mut Play, p: PlayerId, name: &str, to: Sector) {
    s.expects(p, Reason::AssignSector);
    assert_eq!(s.name(s.decision().about.unwrap()), name);
    s.choose(Choice::Sector(to));
}
fn sector(s: &Play, name: &str) -> Option<Sector> {
    let id = s.permanent(name);
    s.game.observe(B).battlefield.iter().find(|o| o.id == id).unwrap().sector
}
/// Space Beleren with creatures of both players in all sectors.
fn divided() -> Play {
    let s = scene().battlefield(A, "Space Beleren (5 loyalty); Hill Giant; Gray Ogre");
    let s = s.battlefield(B, "Memnite; Walking Corpse").hand(A, "2 Kill; Twin; Hush; Memnite");
    let mut s = s.library(A, "9 Swamp").library(B, "9 Swamp").start(A, PrecombatMain);
    // The other player first.
    assign(&mut s, B, "Memnite", Sector::Alpha);
    assign(&mut s, B, "Walking Corpse", Sector::Gamma);
    assign(&mut s, A, "Hill Giant", Sector::Alpha);
    assign(&mut s, A, "Gray Ogre", Sector::Beta);
    s
}

// Opponents assign first, before anyone has priority, and also what enters later. A copy has no
// sector of its own yet. [CR 702.158a, 702.158b, 702.158c, 704.5u]
#[test]
fn assigning_creatures_to_sectors() {
    let mut s = divided();
    s.expects(A, Reason::Priority);
    let all = ["Memnite", "Walking Corpse", "Hill Giant", "Gray Ogre", "Space Beleren"];
    let [alpha, beta, gamma] = Sector::ALL.map(Some);
    assert_eq!(all.map(|n| sector(&s, n)), [alpha, gamma, alpha, beta, None]);
    s.cast_at(A, "Twin", "Hill Giant").pass().pass();
    assign(&mut s, A, "Hill Giant", Sector::Beta);
    assert_eq!(s.options().len(), 1 + s.options().iter().filter(|c| **c != Choice::Pass).count());
    // They stay as they are until there is no space sculptor any more.
    s.cast_at(A, "Kill", "Space Beleren").pass().pass();
    assert_eq!(all[..4].iter().filter(|n| sector(&s, n).is_some()).count(), 0);
}
// An ability of a space sculptor on the stack is enough. [CR 702.158b]
#[test]
fn sectors_while_an_ability_waits() {
    let mut s = divided();
    s.activate_nth("Space Beleren", 1);
    s.cast_at(A, "Kill", "Space Beleren").pass().pass();
    assert_eq!(sector(&s, "Hill Giant"), Some(Sector::Alpha));
    s.pass().pass().expects(A, Reason::ChooseWord).choose(Choice::Sector(Sector::Alpha));
    assert_eq!(["Hill Giant", "Memnite", "Gray Ogre"].map(|n| counters(&s, n)), [1, 1, 0]);
    assert_eq!(sector(&s, "Hill Giant"), None);
}
// [CR 702.158d]
#[test]
fn destroying_a_sector() {
    let mut s = divided();
    s.activate_nth("Space Beleren", 2).pass().pass().choose(Choice::Sector(Sector::Alpha));
    assert_eq!(s.names(A, Zone::Battlefield), ["Gray Ogre"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Walking Corpse"]);
}
// Only from within the same sector. [CR 702.158e]
#[test]
fn blocking_within_a_sector() {
    let mut s = divided();
    s.activate("Space Beleren").pass().pass().attack(&["Hill Giant", "Gray Ogre"]);
    s.to(DeclareBlockers);
    assert_eq!(s.can_block("Memnite"), ["Hill Giant"]);
    assert!(s.can_block("Walking Corpse").is_empty());
    // Only this turn.
    let mut s = divided();
    s.attack(&["Hill Giant", "Gray Ogre"]).to(DeclareBlockers);
    assert_eq!(s.can_block("Memnite").len(), 2);
}

// ---- Living metal ----

// A creature only during its controller's turn. [CR 702.161a]
#[test]
fn living_metal() {
    let s = scene().battlefield(A, "Optimus Prime, Hero (transformed); Hill Giant");
    let s = s.library(A, "9 Swamp").library(B, "9 Swamp");
    let mut s = s.start(A, PrecombatMain);
    let name = "Optimus Prime, Autobot Leader";
    assert!(is_creature(&s, name) && s.game.chars(s.permanent(name)).is(CardType::Artifact));
    s.attack(&["Hill Giant"]).pass().pass().select(&["Hill Giant"]);
    assert_eq!(counters(&s, "Hill Giant"), 2);
    assert!(s.game.chars(s.permanent("Hill Giant")).with(Keyword::Trample));
    s.block(&[]).pass().pass();
    // It dealt combat damage to a player.
    s.pass().pass();
    assert!(is_creature(&s, "Optimus Prime, Hero"));
    let s = scene().battlefield(A, "Optimus Prime, Hero (transformed)").library(B, "9 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.to_turn(B, Upkeep);
    assert!(!is_creature(&s, name));
}

// ---- Craft ----

// It knows which card was exiled to craft it, as long as that is in exile. [CR 702.167c]
#[test]
fn what_was_used_to_craft() {
    let s = scene().battlefield(A, "Jade Seedstones; 7 Forest; Hill Giant").hand(A, "Dig Up");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Jade Seedstones");
    s.pay().pass().pass();
    assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
    assert_eq!(s.stack(), ["Jadeheart Attendant ability"]);
    s.pass().pass();
    assert_eq!(s.life(A), 24);
    let s = scene().battlefield(A, "Jade Seedstones; 7 Forest; Hill Giant").hand(A, "Dig Up");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Jade Seedstones");
    s.pay().pass().pass().cast_at(A, "Dig Up", "Hill Giant").pass().pass().pass().pass();
    assert_eq!(s.life(A), 20);
}

// "One or more", and they no longer count once they are gone from exile. [CR 702.167a, 702.167c]
#[test]
fn crafting_with_one_or_more() {
    let s = scene().battlefield(A, "Saheeli's Lattice; 5 Mountain; Rex; Hill Giant");
    let mut s = s.graveyard(A, "Hatchling").hand(A, "Dig Up").start(A, PrecombatMain);
    s.activate("Saheeli's Lattice").pay().expects(A, Reason::PayCost);
    let Kind::Select { from, min, max, .. } = &s.decision().kind else { panic!("which ones") };
    assert_eq!((from.len(), *min, *max), (2, 1, 2));
    s.select(&["Rex", "Hatchling"]).pass().pass();
    let size = |s: &Play| {
        let c = s.game.chars(s.permanent("Mastercraft Raptor"));
        (c.power, c.toughness)
    };
    assert_eq!(size(&s), (Some(7), Some(4)));
    s.cast_at(A, "Dig Up", "Rex").pass().pass();
    assert_eq!(size(&s), (Some(2), Some(4)));
}

// ---- Double-faced cards that are hidden ----

// Who may look at it sees both faces, and the others nothing. [CR 712.4, 712.14]
#[test]
fn a_double_faced_card_exiled_face_down() {
    let s = scene().library(A, "Optimus Prime, Hero; Hill Giant; Opt; Shock; 5 Swamp");
    let s = s.battlefield(A, "2 Island").hand(A, "Watcher for Tomorrow");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Watcher for Tomorrow").pass().pass().pass().pass();
    s.select(&["Optimus Prime, Hero"]);
    let seen = |p| s.game.observe(p).exile[0].face.clone();
    let face = seen(A).expect("A may look at it");
    assert_eq!(&*face.name, "Optimus Prime, Hero");
    let other = face.other.as_ref().expect("the back face too");
    assert_eq!(&*other.each[0].name, "Optimus Prime, Autobot Leader");
    assert!(seen(B).is_none());
    assert_eq!(&*s.game.observe(B).exile[0].chars.name, "");
}

// ---- Toughness instead of power ----

// [CR 702.184c, 702.184c#1, 510.1a]
#[test]
fn tapestry_warden() {
    let s =
        scene().battlefield(A, "Tapestry Warden; Hull; Hill Giant").battlefield(B, "Hull; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Hull").select(&["Tapestry Warden"]).pass().pass();
    // Its toughness is 4, and that of the other creature isn't greater than its power.
    assert_eq!(counters(&s, "Hull"), 4);
    s.activate("Hull");
    s.pass().pass();
    assert_eq!(counters(&s, "Hull"), 7);
    let mut s = scene().battlefield(A, "Tapestry Warden; Hill Giant").start(A, PrecombatMain);
    s.attack(&["Tapestry Warden", "Hill Giant"]).block(&[]).pass().pass();
    assert_eq!(s.life(B), 13);
}

// ---- Radiation ----

// Only what the ability of rad counters makes the player lose. [CR 729.1a]
#[test]
fn life_lost_from_radiation() {
    let s = scene().battlefield(A, "Strong, the Brutish Thespian").hand(A, "Pain; Glow");
    let mut s = s.library(A, "9 Shock").library(B, "9 Swamp").start(A, Upkeep);
    s.cast(A, "Pain").pass().pass();
    assert_eq!(s.life(A), 18);
    s.cast(A, "Glow").pass().pass().to(PrecombatMain).pass().pass();
    if let Kind::Select { from, .. } = s.decision().kind.clone() {
        s.answer(Answer::Select(from));
    }
    assert_eq!((s.life(A), s.names(A, Zone::Graveyard).len()), (20, 4));
}

// ---- Finding what a card became ----

// A land played because an effect says so gains an ability by that, and keeps it without the effect.
// [CR 400.7i, 611.3d]
#[test]
fn a_land_played_with_serra_paragon() {
    let s = scene().battlefield(A, "Serra Paragon").graveyard(A, "Plains; Swamp; Memnite");
    let mut s = s.hand(A, "2 Kill").start(A, PrecombatMain);
    let swamp = s.find(Zone::Graveyard, A, "Swamp");
    s.choose(Choice::PlayLand(swamp));
    // Only once in this turn, for a land or a spell.
    assert!(!s.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
    assert_eq!(s.options().iter().filter(|c| matches!(c, Choice::Cast(_))).count(), 2);
    s.cast_at(A, "Kill", "Serra Paragon").pass().pass();
    s.cast_at(A, "Kill", "Swamp").pass().pass();
    assert_eq!(s.stack(), ["Swamp ability"]);
    s.pass().pass();
    assert_eq!((s.names(A, Zone::Exile), s.life(A)), (vec!["Swamp".to_string()], 22));
}
// So does a permanent spell, and the permanent it becomes. [CR 400.7b, 400.7h, 611.3d]
#[test]
fn a_spell_cast_with_serra_paragon() {
    let s =
        scene().battlefield(A, "Serra Paragon; 9 Swamp").graveyard(A, "Memnite; Hill Giant; Shock");
    let s = s.library(A, "9 Swamp").library(B, "9 Swamp").hand(A, "2 Kill");
    let mut s = s.start(A, PrecombatMain);
    // Hill Giant costs too much, and Shock isn't a permanent spell.
    let casts = s.options().into_iter().filter(|c| matches!(c, Choice::Cast(_)));
    let names: Vec<_> = casts
        .filter_map(|c| if let Choice::Cast(o) = c { Some(s.name(o)) } else { None })
        .filter(|n| n != "Kill")
        .collect();
    assert_eq!(names, ["Memnite"]);
    s.cast(A, "Memnite").pass().pass().cast_at(A, "Kill", "Memnite").pass().pass().pass().pass();
    assert_eq!((s.names(A, Zone::Exile), s.life(A)), (vec!["Memnite".to_string()], 22));
    // Not in the turns of others, and again in the next of one's own.
    s.to_turn(A, PrecombatMain);
    assert!(s.options().iter().all(|c| !matches!(c, Choice::Cast(o) if s.name(*o) == "Memnite")));
}
// With another effect that lets them play it, they say which one they use. [CR 601.3, 611.3d]
#[test]
fn which_permission() {
    let start = || {
        let s = scene().battlefield(A, "Serra Paragon; Crucible of Worlds").graveyard(A, "Swamp");
        s.hand(A, "Kill").start(A, PrecombatMain)
    };
    for (by, life) in [("Serra Paragon", 22), ("Crucible of Worlds", 20)] {
        let mut s = start();
        let land = s.options().into_iter().find(|c| matches!(c, Choice::PlayLand(_))).unwrap();
        s.choose(land).expects(A, Reason::Permission);
        let from = s.permanent(by);
        let because = |c: &Choice| matches!(c, Choice::Because { obj, .. } if *obj == from);
        let i = s.options().iter().position(because).unwrap();
        let choice = s.options()[i];
        s.choose(choice);
        s.cast_at(A, "Kill", "Swamp").pass().pass();
        if life > 20 {
            s.pass().pass();
        }
        assert_eq!(s.expects(A, Reason::Priority).life(A), life);
    }
}
// The rest of the effect finds the spell that the card became. [CR 400.7h]
#[test]
fn torrential_gearhulk() {
    let s = scene().battlefield(A, "6 Island").graveyard(A, "Opt").library(A, "9 Island");
    let mut s = s.hand(A, "Torrential Gearhulk").start(A, PrecombatMain);
    s.cast(A, "Torrential Gearhulk").pass().pass().target(&["Opt"]).pass().pass();
    s.expects(A, Reason::CastNow).select(&["Opt"]);
    assert_eq!(s.stack(), ["Opt"]);
    s.pass().pass();
    while s.decision().reason != Reason::Priority {
        let Kind::Select { from, min, .. } = s.decision().kind.clone() else { panic!() };
        s.answer(Answer::Select(from[..min].to_vec()));
    }
    assert_eq!(s.names(A, Zone::Exile), ["Opt"]);
    // If it isn't cast, it stays where it is.
    let s = scene().battlefield(A, "6 Island").graveyard(A, "Opt").library(A, "9 Island");
    let mut s = s.hand(A, "Torrential Gearhulk").start(A, PrecombatMain);
    s.cast(A, "Torrential Gearhulk").pass().pass().target(&["Opt"]).pass().pass().select(&[]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Opt"]);
}
// Damage from a spell chosen as the source is prevented when it is a permanent. [CR 400.7c, 609.7a]
#[test]
fn a_permanent_spell_as_a_source() {
    let s = scene().battlefield(A, "4 Mountain").hand(A, "Raging Goblin");
    let mut s = s.battlefield(B, "Circle of Protection: Red; Plains").start(A, PrecombatMain);
    s.cast(A, "Raging Goblin").pass();
    s.priority(B).activate("Circle of Protection: Red").pay().pass().pass();
    s.select(&["Raging Goblin"]).pass().pass();
    s.attack(&["Raging Goblin"]).block(&[]).pass().pass();
    assert_eq!(s.life(B), 20);
}

// ---- Cards revealed on top of a library ----

// What was revealed and then covered is another object once it is revealed again. [CR 401.6, 401.5]
#[test]
fn a_revealed_card_that_was_covered() {
    let run = |steps: &[&str]| {
        let s = scene().battlefield(A, "Future Sight").library(A, "Hill Giant; Opt; 8 Swamp");
        let s = s.graveyard(A, "Memnite").hand(A, "Mark; Cover; Lift");
        let mut s = s.start(A, PrecombatMain);
        for card in steps {
            match *card {
                "Cover" => s.cast_at(A, card, "Memnite"),
                _ => s.cast(A, card),
            };
            s.pass().pass();
        }
        s.to(End).pass().pass();
        s.names(A, Zone::Exile)
    };
    assert_eq!(run(&["Mark"]), ["Hill Giant"]);
    // Still below another one, it is the same.
    assert_eq!(run(&["Mark", "Cover"]), ["Hill Giant"]);
    assert!(run(&["Mark", "Cover", "Lift"]).is_empty());
}

// ---- Two zones at once ----

// The player goes on with 20 life, and says whether it is exiled or destroyed. [CR 400.6, 400.6#1]
#[test]
fn exquisite_archangel() {
    for (to, zone) in [(Zone::Graveyard, "Graveyard"), (Zone::Exile, "Exile")] {
        let s = scene().battlefield(A, "Exquisite Archangel").hand(A, "Quake").life(A, 5);
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Quake").pass().pass().expects(A, Reason::WhereTo);
        assert_eq!(s.options(), [Choice::ToZone(Zone::Graveyard), Choice::ToZone(Zone::Exile)]);
        s.choose(Choice::ToZone(to)).expects(A, Reason::Priority);
        assert!(s.names(A, to).contains(&"Exquisite Archangel".to_string()), "{zone}");
        assert_eq!((s.life(A), s.names(A, Zone::Battlefield).len()), (20, 0));
    }
    // Nothing else happens to it here. The starting life total isn't always 20.
    let s = scene().battlefield(A, "Exquisite Archangel").hand(A, "Pain").life(A, 2);
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Pain").pass().pass().expects(A, Reason::Priority);
    assert_eq!((s.life(A), s.names(A, Zone::Exile)), (20, vec!["Exquisite Archangel".to_string()]));
}

// ---- Main phases ----

// Counted in this turn, whichever kind they are. [CR 505.1b]
#[test]
fn the_second_main_phase() {
    let s = scene().battlefield(A, "Cautious Survivor (tapped); 4 Mountain");
    let mut s = s.hand(A, "Relentless Assault").start(A, PrecombatMain);
    s.to(PostcombatMain);
    assert_eq!(s.stack(), ["Cautious Survivor ability"]);
    s.pass().pass();
    assert_eq!(s.life(A), 22);
    // An additional one after the second is the third.
    s.cast(A, "Relentless Assault").pass().pass().to(BeginCombat).to(PostcombatMain);
    assert!(s.stack().is_empty());
}

// ---- Controlling a player for a while ----

fn decider(s: &Play) -> (PlayerId, PlayerId) {
    (s.decision().player, s.decision().decider)
}
// Only while they search their own library. What they find is exiled, and the other player may play
// it with any mana. [CR 724.2, 724.4, 701.23]
#[test]
fn opposition_agent() {
    let s = scene().battlefield(A, "3 Island").battlefield(B, "Opposition Agent; 6 Swamp");
    let s = s.library(A, "Hill Giant; Forest; Opt").library(B, "9 Swamp").hand(A, "Seek; Look");
    let mut s = s.hand(B, "Hill Giant").start(A, PrecombatMain);
    s.cast(A, "Seek");
    assert_eq!(decider(&s), (A, A));
    s.pass().pass().expects(A, Reason::Search);
    assert_eq!(decider(&s), (A, B));
    let sees = s.game.observe(B);
    let known = sees.players[0].library.len();
    assert_eq!(known, 3);
    s.select(&["Hill Giant"]);
    // Nothing is left for the spell to put into a hand.
    assert_eq!((s.names(A, Zone::Exile), decider(&s)), (vec!["Hill Giant".into()], (A, A)));
    assert_eq!(s.names(A, Zone::Hand), ["Look"]);
    // Searching the library of another player isn't searching one's own.
    s.cast(A, "Look").pass().pass().expects(A, Reason::Search);
    assert_eq!(decider(&s), (A, A));
    s.select(&["Swamp"]);
    assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
    s.to_turn(B, PrecombatMain).cast(B, "Hill Giant").pay().pass().pass();
    assert!(s.names(B, Zone::Battlefield).contains(&"Hill Giant".to_string()));
    // The effect on how it is paid for still knows which spell that was in later turns, and
    // doesn't help with others.
    s.to_turn(A, PrecombatMain).to_turn(B, PrecombatMain);
    assert!(!s.options().iter().any(|c| matches!(c, Choice::Cast(_))));
}
// The effect that was created last is the one that works, here that of the permanent that came
// last. [CR 724.1a, 724.2]
#[test]
fn an_agent_in_a_controlled_turn() {
    let s = scene().library(B, "Forest; 5 Opt").battlefield(A, "Opposition Agent");
    let s = s.hand(A, "Mine").hand(B, "Seek");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Mine").target(&["B"]).pass().pass().to_turn(B, PrecombatMain);
    assert_eq!(decider(&s), (B, A));
    s.cast(B, "Seek").pass().pass().expects(B, Reason::Search);
    assert_eq!(decider(&s), (B, A));
}
// The chosen card is played with the player's own lands, and the player is controlled again as it
// resolves. [CR 724.2, 724.7, 724.4, 724.5, 724.5a]
#[test]
fn word_of_command() {
    let s = scene().battlefield(A, "2 Swamp").hand(A, "Word of Command");
    let s = s.battlefield(B, "Mountain; Forest; Llanowar Elves").hand(B, "Rampant Growth; Shock");
    let mut s = s.library(B, "3 Plains").start(A, PrecombatMain);
    s.begin_cast(A, "Word of Command").target(&["B"]).pay().pass();
    assert_eq!(decider(&s), (B, B));
    s.pass().expects(A, Reason::ChooseObjects).select(&["Rampant Growth"]);
    s.expects(B, Reason::CastNow);
    assert_eq!(decider(&s), (B, A));
    // It has to be this card.
    assert!(s.game.submit(Answer::Select(vec![])).is_err());
    s.select(&["Rampant Growth"]).expects(B, Reason::ManaAbilities);
    let sources = s.options().into_iter().filter_map(|c| match c {
        Choice::Activate { obj, .. } => Some(s.name(obj)),
        _ => None,
    });
    let mut sources = sources.collect::<Vec<_>>();
    sources.sort();
    assert_eq!(sources, ["Forest", "Mountain"]);
    s.pay();
    // Word of Command has finished.
    assert_eq!((s.stack(), decider(&s)), (vec!["Rampant Growth".to_string()], (A, A)));
    s.pass();
    assert_eq!(decider(&s), (B, B));
    s.pass().expects(B, Reason::Search);
    assert_eq!(decider(&s), (B, A));
    s.select(&["Plains"]);
    assert_eq!(s.priority(B).decision().decider, B);
}
// A land is played if they could play one, and nothing happens if the card can't be played.
// [CR 724.7, 305.3]
#[test]
fn word_of_command_for_a_land() {
    for (turn, there) in [(A, 0), (B, 1)] {
        let s = scene().battlefield(A, "2 Swamp").hand(A, "Word of Command").hand(B, "Forest; Opt");
        let mut s = s.library(A, "9 Swamp").library(B, "9 Swamp").start(A, PrecombatMain);
        if turn == B {
            s.to_turn(B, PrecombatMain).priority(A);
        }
        s.begin_cast(A, "Word of Command").target(&["B"]).pay();
        while !s.stack().is_empty() && s.decision().reason == Reason::Priority {
            s.pass();
        }
        s.expects(A, Reason::ChooseObjects).select(&["Forest"]);
        if turn == B {
            s.expects(B, Reason::CastNow).select(&["Forest"]);
            assert_eq!(s.game.player(B).lands_played, 1);
        }
        s.expects(turn, Reason::Priority);
        assert_eq!(s.names(B, Zone::Battlefield).len(), there);
    }
}
// Mana that would be left over makes it illegal. [CR 724.7, 734.1]
#[test]
fn word_of_command_and_too_much_mana() {
    let s = scene().battlefield(A, "2 Swamp").hand(A, "Word of Command");
    let mut s = s.battlefield(B, "Tomb").hand(B, "Sol Ring").start(A, PrecombatMain);
    s.begin_cast(A, "Word of Command").target(&["B"]).pay().pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&["Sol Ring"]).select(&["Sol Ring"]);
    s.pay();
    while s.decision().reason == Reason::UndoMana {
        s.answer(Answer::Choose(0));
    }
    assert_eq!((s.names(B, Zone::Hand), s.game.player(B).mana.len()), (vec!["Sol Ring".into()], 0));
    // They need not try again.
    s.expects(B, Reason::CastNow).select(&[]).expects(A, Reason::Priority);
}

// ---- Circled colors ----

// [CR 207.5]
#[test]
fn cryptic_spires() {
    let s = scene().battlefield(A, "Cryptic Spires (W U)").battlefield(B, "Cryptic Spires (B G)");
    let s = s.library(A, "9 Forest").library(B, "9 Forest");
    let mut s = s.battlefield(A, "Memnite").hand(A, "Double").start(A, PrecombatMain);
    let colors = |s: &mut Play, name: &str| {
        s.activate(name).expects(A, Reason::ManaColor);
        let all = s.options();
        s.answer(Answer::Choose(0));
        all.into_iter().map(|c| if let Choice::Mana(k) = c { k } else { panic!("{c:?}") }).collect()
    };
    let these: Vec<ManaType> = colors(&mut s, "Cryptic Spires");
    assert_eq!(these, [ManaType::White, ManaType::Blue]);
    // They are copied.
    s.begin_cast(A, "Double");
    let theirs = s.game.battlefield().iter().find(|o| s.game.object(**o).unwrap().owner == B);
    let theirs = *theirs.unwrap();
    s.answer(Answer::Select(vec![theirs.into()])).pass().pass();
    let copy = s.game.battlefield().iter().rfind(|o| s.name(**o) == "Cryptic Spires");
    let copy = *copy.unwrap();
    // It enters tapped.
    s.to_turn(B, Upkeep).to_turn(A, PrecombatMain);
    s.choose(Choice::Activate { obj: copy, ability: 1 }).expects(A, Reason::ManaColor);
    assert_eq!(s.options(), [Choice::Mana(ManaType::Black), Choice::Mana(ManaType::Green)]);
    s.answer(Answer::Choose(0));
    // The colors have to be given, and two of them.
    let all = mtg_cards::CardDb::fixtures();
    for name in
        ["Cryptic Spires", "Cryptic Spires (W)", "Cryptic Spires (W W)", "Cryptic Spires (X Y)"]
    {
        assert!(all.deck(&[(1, name)]).is_err(), "{name}");
    }
}

// ---- Choices that depend on others ----

// Chop Down is an instant, and Giant Killer isn't. With Garruk's Horde it is the other way round.
// [CR 601.3e, 601.3e#2, 716.3a]
#[test]
fn an_adventure_on_top_of_the_library() {
    let start = |with: &str| {
        let s = Scenario::new().define(CARDS);
        let s = s.battlefield(A, &format!("{with}; 3 Plains; Rex"));
        s.library(A, "Giant Killer; Forest").start(A, PrecombatMain)
    };
    let ways = |s: &Play| (s.offers("Giant Killer"), s.offers_as("Giant Killer", Form::Side(1)));
    let start = |with| {
        let s = start(with);
        (ways(&s), s)
    };
    let (melek, mut s) = start("Melek, Izzet Paragon");
    assert_eq!(melek, (false, true));
    assert_eq!(start("Garruk's Horde").0, (true, false));
    assert_eq!(start("Memnite").0, (false, false));
    // It was cast from the library, so there is a copy.
    s.cast_side(A, "Giant Killer", 1).target(&["Rex"]).pay();
    assert_eq!(s.stack().len(), 2);
    s.resolve(); // Without choosing another target.
    if s.decision().reason != Reason::Priority {
        s.pass_or_decline();
    }
    s.resolve();
    assert_eq!((s.names(A, Zone::Graveyard), s.stack().len()), (vec!["Rex".into()], 1));
}

fn inscription(lands: &str) -> Play {
    let s = Scenario::new().define(CARDS).battlefield(A, &format!("Hatchling; {lands}"));
    let s = s.battlefield(B, "Memnite").hand(A, "Inscription of Abundance");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Inscription of Abundance");
    s
}
// All modes can be chosen before the kicker cost, which then has to be paid.
// [CR 601.4, 601.4#1, 601.2b, 700.2d]
#[test]
fn modes_of_a_kicked_spell() {
    let mut s = inscription("5 Forest");
    assert!(s.options().contains(&Choice::Done)); // Any number may be none.
    s.mode(0).mode(1).mode(2);
    if s.decision().reason == Reason::OptionalCosts {
        assert_eq!(s.options().len(), 1);
        s.answer(Answer::Choose(0));
    }
    s.target(&["Hatchling"]).target(&["A"]).target(&["Hatchling"]).target(&["Memnite"]).pay();
    assert!(
        s.game.battlefield().iter().filter(|o| s.game.object(**o).unwrap().tapped).count() == 5
    );
    s.resolve();
    assert_eq!(s.life(A), 24);
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
}
// Without the mana for it there is just one, and with one mode it isn't needed. [CR 601.4]
#[test]
fn modes_of_a_spell_that_is_not_kicked() {
    let mut s = inscription("4 Forest");
    assert!(!s.options().contains(&Choice::Done));
    s.mode(1).target(&["A"]).pay().resolve();
    assert_eq!(s.life(A), 22);
    let mut s = inscription("5 Forest");
    s.mode(1).choose(Choice::Done).expects(A, Reason::OptionalCosts);
    assert!(s.options().contains(&Choice::Done));
    s.choose(Choice::Done).target(&["A"]).pay().resolve();
    assert_eq!(s.life(A), 22);
}

// What was sacrificed for the spell is found, and what it destroyed itself. [CR 400.7j]
#[test]
fn finding_what_the_spell_moved() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Hatchling").battlefield(B, "Memnite");
    let mut s = s.hand(A, "Growth").start(A, PrecombatMain);
    s.cast_at(A, "Growth", "Memnite").resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Hatchling"]);
    assert_eq!(s.names(B, Zone::Exile), ["Memnite"]);
}
// Abilities of the two faces of a card can be linked. [CR 607.1b, 712.8]
#[test]
fn linked_abilities_on_both_faces() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Jailer").battlefield(B, "Memnite; Rex");
    let mut s = s.exile(B, "Hatchling").start(A, PrecombatMain);
    s.activate("Jailer").target(&["Memnite"]).resolve();
    assert_eq!(s.names(B, Zone::Exile).len(), 2);
    s.activate("Open Jail").resolve();
    assert_eq!(s.names(B, Zone::Hand), ["Memnite"]);
}
