//! Stickers. CR 123, 613.7k, 702.33h.

use Step::*;
use mtg_cards::{scenario::*, sticker_sheets};
use mtg_engine::{keywords::Keyword, view::Chars};
use std::{collections::BTreeSet, sync::Arc};

const CARDS: &str = r#"[
  (name: "Tickets", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [PutCounters(kind: "ticket", count: N(20), on: You)])]),
  (name: "Glue", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [PutSticker(on: Target(0), slot: "it")])]),
  (name: "Peel", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)]), (what: [In(Battlefield), Not(Among(Target(0)))])],
      effects: [PutSticker(from: Target(0), on: Target(1))])]),
  (name: "Paste", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [PutSticker(on: All([OwnedBy(You), Type(Creature), In(Exile)]))])]),
  (name: "Bear Cub", mana_cost: "{1}{G}", types: [Creature], subtypes: ["Bear"], power: 2, toughness: 2),
  (name: "It That Betrays", mana_cost: "{12}", types: [Creature], power: 11, toughness: 11),
  (name: "Seeker of the Way", mana_cost: "{1}{W}", types: [Creature], power: 2, toughness: 2),
  (name: "Fae of Wishes", mana_cost: "{0}", types: [Creature], power: 1, toughness: 4,
   other: Adventure(name: "Granted", mana_cost: "{0}", types: [Sorcery], subtypes: ["Adventure"],
     abilities: [Spell(effects: [GainLife(who: You, amount: N(1))])])),
  (name: "Imitate", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [Type(Creature)])], effects: [
      BecomeCopy(what: Target(0), of: Target(1), until: Forever)])]),
  (name: "Twin", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Lasting(what: Target(0), does: [LoseAbilities])])]),
  (name: "Resize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Base(power: N(7), toughness: N(7))])])]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "Banish", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Exile)])]),
  (name: "Bounce", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Raise", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Battlefield)])]),
  (name: "Car", mana_cost: "{0}", types: [Artifact], subtypes: ["Vehicle"], power: 1, toughness: 1,
   abilities: [Named(word: Crew, n: N(1))]),
  (name: "Free", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [CastFree(what: All([In(Exile), OwnedBy(You)]))])]),
  (name: "Shrink", mana_cost: "{0}", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(0), toughness: N(1))])]),
  (name: "Beaver", mana_cost: "{0}", types: [Creature], subtypes: ["Beaver"], power: 1, toughness: 3,
   abilities: [Named(word: Mutate, cost: [Mana("{0}")])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
]"#;
const HOT_DOG: &str = "Ancestral Hot Dog Minotaur";

fn scene() -> Scenario {
    Scenario::new().define(CARDS).stickers(A, HOT_DOG).counters(A, 20, "ticket")
}
fn tickets(s: &Play) -> u32 {
    s.game.observe(B).players[0].counters.values().sum()
}
fn of(s: &Play, id: ObjId) -> Arc<Chars> {
    Arc::new(s.game.chars(id).clone())
}
fn size(s: &Play, name: &str) -> (Option<i32>, Option<i32>) {
    let c = of(s, s.permanent(name));
    (c.power, c.toughness)
}
fn flies(s: &Play, id: ObjId) -> bool {
    of(s, id).with(Keyword::Flying)
}
/// Cast Glue on this and put this sticker on it.
fn glue(s: &mut Play, on: &str, what: &str) {
    s.cast_at(A, "Glue", on).pass().pass().sticker(what);
}
/// How many stickers are on it.
fn stuck(s: &Play, id: ObjId) -> usize {
    s.game.observe(B).players[0].stickers.iter().filter(|x| x.on == Some(id)).count()
}
fn stickers_left(s: &Play) -> usize {
    s.game.observe(B).players[0].stickers.iter().filter(|x| x.on.is_none()).count()
}

// ---- Sheets ----

// Three sheets at random of those that a player brings, for all to see.
// [CR 103.2d, 123.2, 123.2a, 123.2b, 123.2c]
#[test]
fn three_sheets_at_random() {
    let all: Vec<_> = sticker_sheets().keys().map(|n| n.to_string()).collect();
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        let s = Scenario::with(|c| c.seed = seed).stickers(A, &all.join(";")).start(A, Upkeep);
        let view = s.game.observe(B);
        let theirs = &view.players[0].stickers;
        let sheets: BTreeSet<_> = theirs.iter().map(|x| x.sticker.sheet.to_string()).collect();
        assert_eq!((theirs.len(), sheets.len()), (30, 3));
        assert!(view.players[1].stickers.is_empty());
        assert_eq!(s.game.observe(A).players[0].stickers, *theirs);
        seen.extend(sheets);
    }
    assert_eq!(seen.len(), all.len());
    // No more than three: those are the ones chosen.
    let s = Scenario::new().stickers(A, &all[..2].join(";")).start(A, Upkeep);
    assert_eq!(s.game.observe(A).players[0].stickers.len(), 20);
}

// ---- Putting stickers on things ----

// Each sticker is on one thing at a time, and costs tickets.
// [CR 107.17, 107.17a, 123.3, 123.3a, 123.3c]
#[test]
fn stickers_and_tickets() {
    let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG).counters(A, 4, "ticket");
    let mut s = s.battlefield(A, "Bear Cub; Hill Giant").hand(A, "4 Glue").start(A, PrecombatMain);
    s.cast_at(A, "Glue", "Hill Giant").pass().pass().expects(A, Reason::WhichSticker);
    // Three names, three pictures, the two abilities, but only the smaller of the sizes.
    assert_eq!(s.options().len(), 9);
    s.sticker("1/4");
    assert_eq!((size(&s, "Hill Giant"), tickets(&s)), ((Some(1), Some(4)), 2));
    s.cast_at(A, "Glue", "Bear Cub").pass().pass();
    // That one is in use, and flying is too expensive now.
    assert_eq!(s.options().len(), 7);
    s.sticker("ability 2");
    assert_eq!((tickets(&s), stickers_left(&s)), (0, 8));
    // The pictures are distinct stickers.
    glue(&mut s, "Bear Cub", "art");
    glue(&mut s, "Bear Cub", "art");
    assert_eq!(stickers_left(&s), 6);
}
// Moving one costs nothing. [CR 123.3d]
#[test]
fn moving_a_sticker() {
    let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG).counters(A, 7, "ticket");
    let s = s
        .battlefield(A, "Bear Cub; Hill Giant")
        .battlefield(B, "Memnite")
        .hand(A, "2 Glue; 2 Peel");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "8/6");
    glue(&mut s, "Bear Cub", "ability 2");
    s.begin_cast(A, "Peel").target(&["Bear Cub"]).target(&["Hill Giant"]).pay().pass().pass();
    assert_eq!(s.options().len(), 2);
    s.sticker("8/6");
    assert_eq!(size(&s, "Bear Cub"), (Some(2), Some(2)));
    assert_eq!((size(&s, "Hill Giant"), tickets(&s)), ((Some(8), Some(6)), 0));
    assert_eq!(stickers_left(&s), 8);
    // Not onto something of another player's.
    s.begin_cast(A, "Peel").target(&["Hill Giant"]).target(&["Memnite"]).pay().resolve();
    assert_eq!(size(&s, "Hill Giant"), (Some(8), Some(6)));
}
// [CR 123.3b]
#[test]
fn not_on_what_others_own() {
    let s = scene().battlefield(B, "Hill Giant").hand(A, "Steal; 2 Glue");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Steal", "Hill Giant").resolve().cast_at(A, "Glue", "Hill Giant").resolve();
    assert!(stuck(&s, s.permanent("Hill Giant")) == 0);
}
// "You may", with something else to choose. [CR 123.3]
#[test]
fn a_robot_with_tickets() {
    for on in ["", "Forest", "Hill Giant"] {
        let s = Scenario::new().stickers(A, HOT_DOG).battlefield(A, "3 Swamp; Hill Giant; Forest");
        let mut s = s.hand(A, "Ticketomaton").start(A, PrecombatMain);
        s.cast_and_resolve(A, "Ticketomaton").pass().pass().expects(A, Reason::StickerOn);
        assert_eq!(s.candidates(), ["Hill Giant", "Ticketomaton"]);
        if on == "Forest" {
            continue;
        }
        s.sticker_on(on);
        if !on.is_empty() {
            s.sticker("art");
        }
        assert_eq!((tickets(&s), stickers_left(&s)), (1, if on.is_empty() { 10 } else { 9 }));
    }
}
// A player without stickers isn't asked.
#[test]
fn no_stickers() {
    let s = Scenario::new().battlefield(A, "3 Swamp").hand(A, "Ticketomaton");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Ticketomaton").resolve();
    assert_eq!(tickets(&s), 1);
}
// A question about stickers for another player is asked again in a sampled game.
#[test]
fn questions_about_stickers_in_a_sampled_game() {
    let s = scene().battlefield(A, "Bear Cub; Hill Giant").hand(A, "Glue");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Glue", "Bear Cub").pass().pass();
    for p in [A, B] {
        let mut g = s.game.sample(p, 1);
        g.run();
        let mut s = Play { game: g };
        s.sticker("Minotaur");
        let mut g = s.game.sample(B, 2);
        g.run();
        let mut s = Play { game: g };
        s.after_words(1);
        assert!(s.names(A, Zone::Battlefield).contains(&"Bear Minotaur Cub".to_string()));
    }
}

// ---- Names ----

// [CR 123.6, 123.6a, 123.6b#1, 612.9]
#[test]
fn a_word_in_a_name() {
    for (n, name) in [(0, "Minotaur Bear Cub"), (1, "Bear Minotaur Cub"), (2, "Bear Cub Minotaur")]
    {
        let s = scene().battlefield(A, "Bear Cub").hand(A, "2 Glue").start(A, PrecombatMain);
        let mut s = s;
        glue(&mut s, "Bear Cub", "Minotaur");
        s.refuses(Answer::Number(3)).after_words(n);
        assert_eq!(s.names(A, Zone::Battlefield), [name]);
        // Another one, among the words there are now.
        glue(&mut s, name, "Hot Dog");
        s.after_words(3);
        assert_eq!(s.names(A, Zone::Battlefield), [format!("{name} Hot Dog")]);
    }
}
// Its controller chooses where. [CR 123.6b]
#[test]
fn the_controller_chooses_the_position() {
    let s = scene().battlefield(A, "Bear Cub").hand(B, "Steal").hand(A, "Glue");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(B, "Steal", "Bear Cub").resolve();
    glue(&mut s, "Bear Cub", "Minotaur");
    s.expects(B, Reason::WhereInName).after_words(0);
    assert_eq!(s.names(B, Zone::Battlefield), ["Minotaur Bear Cub"]);
}
// A permanent without a name gets one, and then its own. [CR 123.6b, 123.6c]
#[test]
fn a_name_for_something_face_down() {
    let s = scene().battlefield(A, "Bear Cub (face down)").hand(A, "Glue");
    let mut s = s.start(A, PrecombatMain);
    let bear = s.game.observe(A).battlefield[0].id;
    glue(&mut s, "Bear Cub", "Minotaur");
    assert_eq!(&*of(&s, bear).name, "Minotaur");
}
// The position is remembered. [CR 123.6c, 123.6c#2]
#[test]
fn a_sticker_and_a_copy() {
    let s = scene().battlefield(A, "It That Betrays; Seeker of the Way").hand(A, "Glue; Imitate");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "It That Betrays", "Minotaur");
    s.after_words(3);
    let it = s.permanent("It That Betrays Minotaur");
    s.begin_cast(A, "Imitate").target(&["It That Betrays Minotaur"]);
    s.target(&["Seeker of the Way"]).pay().resolve();
    assert_eq!(&*of(&s, it).name, "Seeker of the Minotaur Way");
}
// Timestamps decide. [CR 123.6c#3, 613.7k]
#[test]
fn a_sticker_and_witness_protection() {
    let s = scene().battlefield(A, "Bear Cub; Island").hand(A, "2 Glue; Witness Protection");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "Minotaur");
    s.after_words(0);
    let bear = s.permanent("Minotaur Bear Cub");
    s.cast_at(A, "Witness Protection", "Minotaur Bear Cub").resolve();
    assert_eq!(&*of(&s, bear).name, "Legitimate Businessperson");
    // A later one is added.
    glue(&mut s, "Legitimate Businessperson", "Ancestral");
    s.after_words(1);
    assert_eq!(&*of(&s, bear).name, "Legitimate Ancestral Businessperson");
}
// From exile to the stack, back to exile, and onto the battlefield.
// [CR 123.5, 123.6c, 123.6c#1, 400.7m]
#[test]
fn granted_a_word() {
    let s = scene().exile(A, "Fae of Wishes").hand(A, "Paste; Free").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Paste").pass().pass().sticker("Minotaur").after_words(2);
    assert_eq!(s.names(A, Zone::Exile), ["Fae of Minotaur Wishes"]);
    s.cast(A, "Free").pass().pass().select(&["Fae of Minotaur Wishes"]);
    s.expects(A, Reason::CastAs);
    let card = s.find(Zone::Exile, A, "Fae of Minotaur Wishes");
    s.choose(Choice::CastAs { card, form: Form::Side(1) });
    assert_eq!(s.stack(), ["Granted Minotaur"]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Fae of Minotaur Wishes"]);
    s.cast(A, "Fae of Minotaur Wishes").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Fae of Minotaur Wishes"]);
}
// Two legendary permanents with different names now. [CR 123.6, 704.5j]
#[test]
fn different_names() {
    for renamed in [false, true] {
        let s = scene()
            .battlefield(A, "Angelic Harold; Plains; 2 Island")
            .hand(A, "Glue; Angelic Harold");
        let mut s = s.start(A, PrecombatMain);
        glue(&mut s, "Angelic Harold", if renamed { "Minotaur" } else { "art" });
        if renamed {
            s.after_words(2);
        }
        s.cast(A, "Angelic Harold").pass().pass();
        if renamed {
            s.pass().pass().sticker_on("");
            assert_eq!(s.names(A, Zone::Battlefield).len(), 5);
        } else {
            s.expects(A, Reason::LegendRule);
        }
    }
}
// [CR 123.6a]
#[test]
fn three_words_or_more() {
    let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG);
    let s = s.battlefield(A, "Bear Cub; Hill Giant; Plains; 2 Island").hand(A, "Angelic Harold");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Angelic Harold").pass().pass().sticker_on("Bear Cub");
    // Only name stickers.
    assert_eq!(s.options().len(), 3);
    s.sticker("Minotaur").after_words(1);
    assert_eq!(size(&s, "Bear Minotaur Cub"), (Some(3), Some(3)));
    assert_eq!(size(&s, "Hill Giant"), (Some(3), Some(3)));
}
// [CR 123.6d]
#[test]
fn letters_on_name_stickers() {
    let s = scene().battlefield(A, "_____ Balls of Fire").hand(A, "2 Glue").library(B, "Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Glue", "_____ Balls of Fire").pass().pass().sticker("Hot Dog");
    s.after_words(0).target(&["B"]).resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Hot Dog Balls of Fire"]);
    // Two in the first and one in "Minotaur": not those in its own name.
    assert_eq!(s.life(B), 18);
    glue(&mut s, "Hot Dog Balls of Fire", "Minotaur");
    s.after_words(5).target(&["B"]).resolve();
    assert_eq!(s.life(B), 15);
}
// [CR 123.6e]
#[test]
fn unique_vowels() {
    for (word, n) in [("Ancestral", 2), ("Hot Dog", 1), ("Minotaur", 4), ("", 0)] {
        let s = Scenario::new().stickers(A, HOT_DOG).battlefield(A, "3 Mountain");
        let mut s = s.hand(A, "_____ Goblin").start(A, PrecombatMain);
        s.cast_and_resolve(A, "_____ Goblin").pass().pass();
        s.sticker_on(if word.is_empty() { "" } else { "_____ Goblin" });
        if !word.is_empty() {
            s.sticker(word).after_words(0);
            assert_eq!(s.names(A, Zone::Battlefield)[3], format!("{word} Goblin"));
        }
        assert_eq!(s.mana(A), vec![ManaType::Red; n], "{word}");
    }
}
#[test]
fn a_wolf_in_minotaur_clothing() {
    let s = Scenario::new().stickers(A, HOT_DOG).battlefield(A, "4 Swamp");
    let s = s.battlefield(B, "5 Runeclaw Bear").hand(A, "Wolf in _____ Clothing");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Wolf in _____ Clothing").pass().pass();
    s.sticker_on("Wolf in _____ Clothing").sticker("Minotaur").after_words(2);
    assert!(s.names(A, Zone::Battlefield).contains(&"Wolf in Minotaur Clothing".to_string()));
    // Four different vowels.
    let Kind::Select { from, max, .. } = &s.decision().kind else { panic!("no targets") };
    assert_eq!((from.len(), *max), (6, 4));
    s.target(&["Runeclaw Bear", "Runeclaw Bear#2"]).resolve();
    assert_eq!(size(&s, "Runeclaw Bear#2"), (Some(1), Some(1)));
    assert_eq!(size(&s, "Runeclaw Bear#3"), (Some(2), Some(2)));
}

// ---- Abilities, and power and toughness ----

// [CR 123.7, 123.7a, 613.1f]
#[test]
fn abilities_on_stickers() {
    let s =
        scene().battlefield(A, "Bear Cub; Clandestine Chameleon").hand(A, "2 Glue; 2 Hush; Kill");
    let mut s = s.start(A, PrecombatMain);
    let (bear, lizard) = (s.permanent("Bear Cub"), s.permanent("Clandestine Chameleon"));
    s.cast_at(A, "Hush", "Bear Cub").resolve();
    glue(&mut s, "Bear Cub", "ability 3");
    assert!(flies(&s, bear) && flies(&s, lizard));
    // It loses it, but it is still on the sticker.
    s.cast_at(A, "Hush", "Bear Cub").resolve();
    assert!(!flies(&s, bear) && flies(&s, lizard));
    // Also in the graveyard.
    s.cast_at(A, "Kill", "Bear Cub").resolve();
    assert!(flies(&s, lizard) && flies(&s, s.find(Zone::Graveyard, A, "Bear Cub")));
}
// An ability that works in a graveyard. [CR 123.5, 123.7]
#[test]
fn casting_a_card_with_a_sticker() {
    let s = Scenario::new().define(CARDS).stickers(A, "Eldrazi Guacamole Tightrope");
    let s = s.counters(A, 5, "ticket").battlefield(A, "Bear Cub; 2 Forest").hand(A, "Glue; Kill");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "ability 5");
    s.cast_at(A, "Kill", "Bear Cub").resolve();
    s.cast_and_resolve(A, "Bear Cub");
    assert_eq!((s.life(A), size(&s, "Bear Cub")), (18, (Some(2), Some(2))));
    assert_eq!(stuck(&s, s.permanent("Bear Cub")), 1);
}
// [CR 123.8, 613.4b, 613.7k]
#[test]
fn power_and_toughness() {
    let s = scene().battlefield(A, "Bear Cub; Car; Forest").hand(A, "4 Glue; Resize; Kill");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "8/6");
    assert_eq!(size(&s, "Bear Cub"), (Some(8), Some(6)));
    s.cast_at(A, "Resize", "Bear Cub").resolve();
    assert_eq!(size(&s, "Bear Cub"), (Some(7), Some(7)));
    // The latest one counts.
    glue(&mut s, "Bear Cub", "1/4");
    assert_eq!(size(&s, "Bear Cub"), (Some(1), Some(4)));
    s.cast_at(A, "Kill", "Bear Cub").resolve();
    let bear = of(&s, s.find(Zone::Graveyard, A, "Bear Cub"));
    assert_eq!((bear.power, bear.toughness), (Some(1), Some(4)));
}
// A Vehicle card has it in other zones, and on the battlefield while it is a creature. [CR 123.8]
#[test]
fn a_sticker_on_a_vehicle() {
    let s = scene().battlefield(A, "Car; Bear Cub; Forest").hand(A, "2 Glue; 2 Kill");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Car", "8/6");
    assert_eq!(size(&s, "Car"), (None, None));
    s.activate("Car").select(&["Bear Cub"]).resolve();
    assert_eq!(size(&s, "Car"), (Some(8), Some(6)));
    s.cast_at(A, "Kill", "Car").resolve();
    let car = of(&s, s.find(Zone::Graveyard, A, "Car"));
    assert_eq!((car.power, car.toughness), (Some(8), Some(6)));
    // Not on a land card.
    glue(&mut s, "Forest", "1/4");
    s.cast_at(A, "Kill", "Forest").resolve();
    assert_eq!(of(&s, s.find(Zone::Graveyard, A, "Forest")).power, None);
}
// What is printed on them, not what the creatures have. [CR 123.8a]
#[test]
fn an_ambassador_counts_stickers() {
    let s = scene().battlefield(A, "Ambassador Blorpityblorpboop; Bear Cub; Forest");
    let mut s = s.hand(A, "3 Glue; Resize").start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "8/6");
    glue(&mut s, "Forest", "1/4");
    s.cast_at(A, "Resize", "Bear Cub").resolve();
    s.pass().pass().pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(size(&s, "Ambassador Blorpityblorpboop"), (Some(9), Some(10)));
}

// The object gets a new timestamp as it moves, and right after it its stickers, in the same order.
// [CR 123.6c, 613.7k]
#[test]
fn timestamps_of_stickers() {
    let s = scene().battlefield(A, "Bear Cub").hand(A, "2 Glue; Shrink; Kill; Raise");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "8/6");
    glue(&mut s, "Bear Cub", "1/4");
    s.cast(A, "Shrink").resolve();
    assert_eq!(size(&s, "Bear Cub"), (Some(0), Some(1)));
    s.cast_at(A, "Kill", "Bear Cub").resolve().cast_at(A, "Raise", "Bear Cub").resolve();
    assert_eq!(size(&s, "Bear Cub"), (Some(1), Some(4)));
}

// ---- Objects with stickers ----

// [CR 123.4, 123.9]
#[test]
fn stickered_permanents() {
    let s = scene().battlefield(A, "Big Winner; Baaallerina; Forest; 3 Island; Bear Cub");
    let mut s = s.hand(A, "2 Glue; Bounce").start(A, PrecombatMain);
    let tramples = |s: &Play| of(s, s.permanent("Big Winner")).with(Keyword::Trample);
    assert!(!tramples(&s) && !s.can_activate("Baaallerina"));
    glue(&mut s, "Forest", "art");
    assert!(tramples(&s) && !s.can_activate("Baaallerina"));
    s.cast_at(A, "Bounce", "Forest").resolve();
    assert!(!tramples(&s));
    glue(&mut s, "Bear Cub", "Minotaur");
    s.after_words(0).activate("Baaallerina").target(&["Minotaur Bear Cub"]).pay().resolve();
    assert!(tramples(&s) && flies(&s, s.permanent("Minotaur Bear Cub")));
}
// They stay in public zones, and in a hidden one they come off and can be used again.
// [CR 123.5, 400.7m]
#[test]
fn stickers_and_zones() {
    let s = scene().battlefield(A, "Bear Cub").hand(A, "Glue; Kill; Raise; Banish");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "ability 3");
    s.cast_at(A, "Kill", "Bear Cub").resolve().cast_at(A, "Raise", "Bear Cub").resolve();
    assert!(flies(&s, s.permanent("Bear Cub")));
    s.cast_at(A, "Banish", "Bear Cub").resolve();
    assert!(flies(&s, s.find(Zone::Exile, A, "Bear Cub")));
    assert_eq!(stickers_left(&s), 9);

    let s = scene().battlefield(A, "Bear Cub").hand(A, "2 Glue; Bounce");
    let mut s = s.start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "ability 3");
    s.cast_at(A, "Bounce", "Bear Cub").resolve();
    assert!(!flies(&s, s.find(Zone::Hand, A, "Bear Cub")));
    assert_eq!(stickers_left(&s), 10);
}
// Stickers aren't copied. [CR 123.1, 707.2]
#[test]
fn copies_have_no_stickers() {
    let s = scene().battlefield(A, "Bear Cub").hand(A, "Glue; Twin").start(A, PrecombatMain);
    let mut s = s;
    glue(&mut s, "Bear Cub", "8/6");
    s.cast_at(A, "Twin", "Bear Cub").resolve();
    assert_eq!(size(&s, "Bear Cub#2"), (Some(2), Some(2)));
}
#[test]
fn stickers_in_a_graveyard() {
    let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG).graveyard(A, "Bear Cub; Hill Giant");
    let mut s = s.battlefield(A, "8 Swamp").hand(A, "Scampire").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Scampire").pass().pass().sticker_on("Bear Cub").sticker("art");
    s.activate("Scampire");
    assert_eq!(s.candidates(), ["Bear Cub"]);
    s.target(&["Bear Cub"]).pay().resolve();
    assert_eq!(stuck(&s, s.permanent("Bear Cub")), 1);
}
// [CR 123.3]
#[test]
fn triggers_on_stickers() {
    let s = scene().battlefield(A, "Tusk and Whiskers; Bear Cub; Forest").hand(A, "4 Glue");
    let mut s = s.graveyard(A, "Unlawful Entry").start(A, PrecombatMain);
    glue(&mut s, "Forest", "ability 3");
    glue(&mut s, "Forest", "art");
    assert!(s.stack().is_empty());
    glue(&mut s, "Bear Cub", "ability 2");
    s.resolve();
    assert_eq!(size(&s, "Bear Cub"), (Some(3), Some(3)));
    glue(&mut s, "Bear Cub", "art");
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(s.names(A, Zone::Hand), ["Unlawful Entry"]);
}
// Up to a ticket cost, without paying it. [CR 123.3c, 123.7a]
#[test]
fn a_pin_collection() {
    let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG).hand(A, "Pin Collection");
    let mut s = s.battlefield(A, "Bear Cub; 5 Plains").start(A, PrecombatMain);
    s.begin_cast(A, "Pin Collection").x(2).pay().resolve().pass().pass();
    s.sticker_on("Pin Collection").activate("Pin Collection").target(&["Bear Cub"]).pay().resolve();
    let bear = of(&s, s.permanent("Bear Cub"));
    assert_eq!((bear.power, bear.with(Keyword::Afflict), tickets(&s)), (Some(3), true, 0));
}
#[test]
fn power_of_pictures() {
    let s = Scenario::new()
        .define(CARDS)
        .stickers(A, HOT_DOG)
        .hand(A, "Roxi, Publicist to the Stars; Kill");
    let mut s = s.battlefield(A, "Bear Cub; 2 Island; 2 Mountain").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Roxi, Publicist to the Stars").pass().pass();
    s.sticker_on("Bear Cub")
        .sticker("art")
        .sticker_on("Roxi, Publicist to the Stars")
        .sticker("art");
    assert_eq!(size(&s, "Roxi, Publicist to the Stars").0, Some(2));
    s.cast_at(A, "Kill", "Bear Cub").resolve();
    assert_eq!(size(&s, "Roxi, Publicist to the Stars").0, Some(2));
}

// ---- Sticker kicker ----

// The sticker is put on the spell as its costs are paid. [CR 123.5, 702.33h]
#[test]
fn sticker_kicker() {
    for kicked in [false, true] {
        let s = Scenario::new().define(CARDS).stickers(A, HOT_DOG).hand(A, "Bear Cub");
        let mut s = s.battlefield(A, "Wicker Picker; 4 Forest").start(A, PrecombatMain);
        s.begin_cast(A, "Bear Cub");
        let cost = |c: &Choice| matches!(c, Choice::OptionalCost(_));
        let kicker = s.options().into_iter().find(cost).unwrap();
        if kicked {
            s.choose(kicker).pay().sticker_on("Bear Cub").sticker("Minotaur").after_words(0);
            assert_eq!((s.stack(), tickets(&s)), (vec!["Minotaur Bear Cub".to_string()], 1));
        } else {
            s.choose(Choice::Done).pay();
        }
        s.resolve();
        let name = if kicked { "Minotaur Bear Cub" } else { "Bear Cub" };
        assert!(s.names(A, Zone::Battlefield).contains(&name.to_string()));
        assert_eq!(s.names(A, Zone::Battlefield).len(), 6);
    }
}

// ---- Permanents of several cards ----

/// Graf Rats and Midnight Scavengers meld.
fn meld(s: &mut Play) {
    s.to(BeginCombat).pass().pass().expects(A, Reason::ChooseObjects);
    s.select(&["Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.resolve();
    }
}
// [CR 123.5a, 123.5c]
#[test]
fn melding_with_stickers() {
    let s = scene().battlefield(A, "Graf Rats; Midnight Scavengers").hand(A, "2 Glue; Kill");
    let mut s = s.library(A, "9 Forest").start(A, PrecombatMain);
    glue(&mut s, "Graf Rats", "ability 3");
    glue(&mut s, "Midnight Scavengers", "ability 2");
    meld(&mut s);
    let host = of(&s, s.permanent("Chittering Host"));
    assert!(host.with(Keyword::Flying) && host.with(Keyword::Afflict));
    s.cast_at(A, "Kill", "Chittering Host").pass().pass();
    s.expects(A, Reason::GraveyardOrder).select(&["Graf Rats", "Midnight Scavengers"]);
    s.expects(A, Reason::KeepStickers).select(&["Midnight Scavengers"]);
    let stuck = |name| stuck(&s, s.find(Zone::Graveyard, A, name));
    assert_eq!((stuck("Midnight Scavengers"), stuck("Graf Rats")), (2, 0));
}
// They are on the merged permanent, whichever card is on top. [CR 123.5b, 123.5c, 613.7k]
#[test]
fn mutating_with_stickers() {
    for (over, kept) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
        let s = scene().battlefield(A, "Bear Cub; Shrink").hand(A, "2 Glue; Beaver; Kill");
        let mut s = s.start(A, PrecombatMain);
        glue(&mut s, "Bear Cub", "8/6");
        glue(&mut s, "Bear Cub", "1/4");
        s.begin_cast(A, "Beaver");
        if s.decision().reason == Reason::WhichCost {
            let way = s.options().into_iter().find(|c| matches!(c, Choice::AlternativeCost(_)));
            s.choose(way.unwrap());
        }
        s.target(&["Bear Cub"]).pay().pass().pass().yes_no(A, Reason::MergeOver, over);
        let name = if over { "Beaver" } else { "Bear Cub" };
        assert_eq!((size(&s, name), stuck(&s, s.permanent(name))), ((Some(1), Some(4)), 2));
        s.cast_at(A, "Kill", name).pass().pass();
        s.expects(A, Reason::GraveyardOrder);
        let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
        // The oldest comes first.
        s.answer(Answer::Select(from.clone())).expects(A, Reason::KeepStickers);
        s.answer(Answer::Select(vec![from[kept]]));
        let on = |card| stuck(&s, s.find(Zone::Graveyard, A, card));
        let wanted = if kept == 1 { (2, 0) } else { (0, 2) };
        assert_eq!((on("Beaver"), on("Bear Cub")), wanted);
    }
}
// To a hidden zone they go with none of them. [CR 123.5]
#[test]
fn melded_cards_return_to_a_hand() {
    let s = scene().battlefield(A, "Graf Rats; Midnight Scavengers").hand(A, "Glue; Bounce");
    let mut s = s.library(A, "9 Forest").start(A, PrecombatMain);
    glue(&mut s, "Graf Rats", "ability 3");
    meld(&mut s);
    s.cast_at(A, "Bounce", "Chittering Host").resolve();
    assert_eq!(stickers_left(&s), 10);
}

// ---- Other games ----

// The stickers on what is in the main game are in use. [CR 123.2c, 123.3]
#[test]
fn stickers_in_a_subgame() {
    let s =
        scene().battlefield(A, "Bear Cub").library(A, "20 Ticketomaton").library(B, "20 Forest");
    let mut s = s.hand(A, "Glue; Smaller Game").start(A, PrecombatMain);
    glue(&mut s, "Bear Cub", "8/6");
    s.cast(A, "Smaller Game").pass().pass();
    assert_eq!(s.game.observe(A).players[0].stickers.len(), 10);
    s.game.concede(B);
    s.game.run();
    assert_eq!(size(&s, "Bear Cub"), (Some(8), Some(6)));
}
