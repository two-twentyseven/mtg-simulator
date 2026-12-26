//! What a deck may consist of. CR 100.2, 100.4, 903.5, 903.12, 903.13, 702.124.

use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Leader,
    card::CardDef,
    decision::Reason,
    decks::{Boosters, Format, problems},
    types::Color,
};
use std::sync::{Arc, LazyLock};

/// Cards that are only there to be in decks.
static DB: LazyLock<CardDb> = LazyLock::new(|| {
    let mut db = CardDb::fixtures().clone();
    let mut all = String::from(
        r#"[
      (name: "Lead", mana_cost: "{1}", supertypes: [Legendary], types: [Creature]),
      (name: "Red Lead", mana_cost: "{R}", supertypes: [Legendary], types: [Creature]),
      (name: "Gold Lead", mana_cost: "{R}{G}", supertypes: [Legendary], types: [Creature]),
      (name: "Walker", mana_cost: "{1}", supertypes: [Legendary], types: [Planeswalker], loyalty: 3),
      (name: "Wagon", mana_cost: "{1}", supertypes: [Legendary], types: [Artifact],
       subtypes: ["Vehicle"], power: 3, toughness: 3),
      (name: "Shuttle", mana_cost: "{1}", supertypes: [Legendary], types: [Artifact],
       subtypes: ["Spacecraft"], abilities: [Keyword(Station), Static(
         only_if: Compare(Counters("charge", This), Ge, N(8)),
         does: [CardTypes(types: [Creature], keep: true), Base(power: N(1), toughness: N(5))])]),
      (name: "Station Nine", mana_cost: "{1}", supertypes: [Legendary], types: [Artifact],
       subtypes: ["Spacecraft"], abilities: [Keyword(Station), Static(
         what: [Type(Creature), ControlledBy(You)],
         only_if: Compare(Counters("charge", This), Ge, N(9)),
         does: [Boost(power: N(3), toughness: N(3))])]),
      (name: "Statue", mana_cost: "{1}", supertypes: [Legendary], types: [Artifact]),
      (name: "The Doctor", mana_cost: "{U}", supertypes: [Legendary], types: [Creature],
       subtypes: ["Time Lord", "Doctor"]),
      (name: "The Human Doctor", mana_cost: "{U}", supertypes: [Legendary], types: [Creature],
       subtypes: ["Human", "Time Lord", "Doctor"]),
      (name: "Another Friend", mana_cost: "{B}", supertypes: [Legendary], types: [Creature],
       abilities: [Keyword(FriendsForever)]),
      (name: "Survivor", mana_cost: "{B}", supertypes: [Legendary], types: [Creature],
       abilities: [Keyword(Survivors)]),
      (name: "Both", mana_cost: "{B}", supertypes: [Legendary], types: [Creature],
       abilities: [Keyword(Partner), Keyword(FriendsForever)]),
      (name: "Admirer", mana_cost: "{G}", supertypes: [Legendary], types: [Creature],
       abilities: [Named(word: PartnerWith, what: [Named("Lead")])]),
      (name: "Endless Library", mana_cost: "{U}", supertypes: [Legendary], types: [Creature],
       abilities: [DeckRule(NoMaximum)]),
      (name: "Small Friend", mana_cost: "{1}", types: [Creature], abilities: [
       Companion(each: [Type(Creature)], is: [ManaValue(Le, N(2))])]),
      (name: "Red Friend", mana_cost: "{R}", types: [Creature], abilities: [
       Companion(each: [Type(Creature)], is: [ManaValue(Le, N(2))])]),
      (name: "Red Angel", mana_cost: "{R}", types: [Creature], subtypes: ["Angel"]),
      (name: "Red Shaman", mana_cost: "{R}", types: [Creature], subtypes: ["Shaman"]),
      (name: "Island Forest", types: [Land], subtypes: ["Island", "Forest"]),
      (name: "Old Bear", same_as: "Runeclaw Bear", mana_cost: "{1}{G}", types: [Creature]),
    "#,
    );
    for n in 0..99 {
        all += &format!("(name: \"Thing {n}\", mana_cost: \"{{1}}\", types: [Artifact]),");
    }
    db.add_ron(&(all + "]")).unwrap();
    db
});

/// `"2 Forest; Memnite; 60 Things"`: `Things` are colorless cards, all different.
fn cards(list: &str) -> Vec<Arc<CardDef>> {
    let mut out = vec![];
    for entry in list.split(';').map(str::trim).filter(|e| !e.is_empty()) {
        let (n, name) = match entry.split_once(' ') {
            Some((n, name)) if n.parse::<usize>().is_ok() => (n.parse().unwrap(), name),
            _ => (1, entry),
        };
        for i in 0..n {
            let name = if name == "Things" { &format!("Thing {i}") } else { name };
            out.push(DB.find(name).unwrap_or_else(|| panic!("no card {name:?}")));
        }
    }
    out
}
/// `"The Prismatic Piper: Blue"` with a color chosen for it.
fn leaders(list: &str) -> Vec<Leader> {
    let leader = |entry: &str| {
        let (name, color) = entry.split_once(": ").unwrap_or((entry, ""));
        let color = match color {
            "" => None,
            "Blue" => Some(Color::Blue),
            "Red" => Some(Color::Red),
            c => panic!("{c}"),
        };
        Leader { card: DB.find(name).unwrap_or_else(|| panic!("no card {name:?}")), color }
    };
    list.split(';').map(|e| leader(e.trim())).collect()
}
#[track_caller]
fn check(main: &str, side: &str, format: &Format, expected: &[&str]) {
    let deck = Deck { main: cards(main), sideboard: cards(side), ..Deck::default() };
    assert_eq!(problems(&deck, format), expected, "{main} / {side}");
}
/// A Commander or Brawl deck with these commanders and other cards, filled up with `Things`.
#[track_caller]
fn led(by: &str, main: &str, format: &Format, expected: &[&str]) {
    let commanders = leaders(by);
    let mut main = cards(main);
    let size = if matches!(format, Format::Commander) { 100 } else { 60 };
    let things = size - main.len() - commanders.len();
    main.extend(cards(&format!("{things} Things")));
    let deck = Deck { main, commanders, ..Deck::default() };
    assert_eq!(problems(&deck, format), expected, "{by}");
}

// ---- Constructed and limited ----

// [CR 100.2a, 100.4a, 100.5, 103.2a, 201.3b]
#[test]
fn constructed_decks() {
    let f = &Format::Constructed;
    check("60 Forest", "", f, &[]);
    check("56 Forest; 4 Memnite", "15 Island", f, &[]);
    check("300 Forest", "", f, &[]);
    check("59 Forest", "", f, &["a deck needs 60 cards and this one has 59"]);
    check("60 Forest; 5 Memnite", "", f, &["5 Memnite, and there can be 4"]);
    // Together with the sideboard.
    check("60 Forest; 3 Memnite", "2 Memnite", f, &["5 Memnite, and there can be 4"]);
    check("60 Forest", "16 Forest", f, &["a sideboard can have 15 cards and this one has 16"]);
    // Two names for the same card, and a land that isn't basic.
    let both = "60 Forest; 3 Old Bear; 2 Runeclaw Bear";
    check(both, "", f, &["5 Runeclaw Bear, and there can be 4"]);
    check("60 Forest; 5 Command Tower", "", f, &["5 Command Tower, and there can be 4"]);
    let deck = Deck { main: cards("60 Forest"), commanders: leaders("Lead"), ..Deck::default() };
    assert_eq!(problems(&deck, f), ["only Commander decks have commanders"]);
}

// [CR 113.6n]
#[test]
fn cards_with_a_limit_of_their_own() {
    let f = &Format::Constructed;
    check("20 Swamp; 40 Relentless Rats", "2 Relentless Rats", f, &[]);
    check("53 Mountain; 7 Seven Dwarves", "", f, &[]);
    check(
        "53 Mountain; 7 Seven Dwarves",
        "Seven Dwarves",
        f,
        &["8 Seven Dwarves, and there can be 7"],
    );
    led("Yuriko, the Tiger's Shadow", "30 Relentless Rats", &Format::Commander, &[]);
}

// Any basic lands, and as much of the rest as there is. [CR 100.2b, 100.4b, 905.1d]
#[test]
fn limited_decks() {
    let f = &Format::Limited { pool: cards("7 Memnite; 2 Hill Giant; Forest") };
    check("33 Mountain; 7 Memnite", "2 Hill Giant", f, &[]);
    check("33 Mountain; 5 Memnite; 2 Hill Giant", "2 Memnite", f, &[]);
    let few = "a deck needs 40 cards and this one has 39";
    check("32 Mountain; 7 Memnite", "2 Hill Giant", f, &[few]);
    let more = "3 Hill Giant, and 2 in the card pool";
    check("33 Mountain; 7 Memnite", "3 Hill Giant", f, &[more]);
    check(
        "40 Mountain; 7 Memnite; Gray Ogre",
        "2 Hill Giant",
        f,
        &["1 Gray Ogre, and 0 in the card pool"],
    );
    // What isn't played is in the sideboard.
    let left = "1 Hill Giant of the card pool isn't in the sideboard";
    check("33 Mountain; 7 Memnite", "Hill Giant", f, &[left]);
}

// Conspiracies are only for limited play, and never in the deck itself. Advantageous Proclamation
// makes the smallest deck five cards smaller, and two of them ten. [CR 315.1, 315.3, 315.5a]
#[test]
fn conspiracies_beside_a_deck() {
    let one = "1 Advantageous Proclamation";
    let f = &Format::Limited { pool: cards("7 Memnite; 2 Advantageous Proclamation") };
    check("33 Mountain; 7 Memnite", &format!("2{}", &one[1..]), f, &[]);
    check("23 Mountain; 7 Memnite", &format!("2{}", &one[1..]), f, &[]);
    let few = "a deck needs 30 cards and this one has 29";
    check("22 Mountain; 7 Memnite", &format!("2{}", &one[1..]), f, &[few]);
    let only = "conspiracies are only for limited play";
    let fewer = "a deck needs 55 cards and this one has 54";
    check("54 Forest", one, &Format::Constructed, &[fewer, only]);
}
// Twenty schemes, up to two with the same name; or ten in a Commander game, all different.
// [CR 904.3, 904.13d]
#[test]
fn scheme_decks() {
    let all = cards(
        "Behold the Power of Destruction; Look Skyward and Despair; Roots of All Evil; \
         The Iron Guardian Stirs; This World Belongs to Me; There Is No Refuge; \
         I Delight in Your Convulsions; Time Bends to My Will; Plots That Span Centuries; \
         The Very Soil Shall Shake",
    );
    let of = |schemes: Vec<Arc<CardDef>>, led: bool| {
        let (main, commanders) = match led {
            true => (cards("99 Things"), leaders("Lead")),
            false => (cards("60 Forest"), vec![]),
        };
        let f = if led { Format::Commander } else { Format::Constructed };
        problems(&Deck { main, commanders, schemes, ..Deck::default() }, &f)
    };
    let twice = [all.clone(), all.clone()].concat();
    assert_eq!(of(twice.clone(), false), [""; 0]);
    let few = "a scheme deck needs 20 cards and this one has 19";
    assert_eq!(of(twice[1..].to_vec(), false), [few]);
    let many = "3 Roots of All Evil in the scheme deck, and there can be 2";
    assert_eq!(of([twice.clone(), cards("Roots of All Evil")].concat(), false), [many]);

    assert_eq!(of(all.clone(), true), [""; 0]);
    let few = "a scheme deck needs 10 cards and this one has 9";
    assert_eq!(of(all[1..].to_vec(), true), [few]);
    let many = "2 Roots of All Evil in the scheme deck, and there can be 1";
    assert_eq!(of([all, cards("Roots of All Evil")].concat(), true), [many]);
}

// [CR 123.2a, 123.2b, 718.2a, 718.2b]
#[test]
fn attraction_decks_and_stickers() {
    let names: Vec<_> = DB.iter().filter(|c| c.is_attraction()).cloned().collect();
    assert!(names.len() >= 10);
    let sheets: Vec<_> = mtg_cards::sticker_sheets().values().cloned().collect();
    let pool = [cards("60 Memnite"), names[..2].to_vec(), names[..2].to_vec()].concat();
    let limited = Format::Limited { pool };
    let of = |attractions: &[Arc<CardDef>], stickers: usize, format: &Format| {
        let main =
            cards(if matches!(format, Format::Constructed) { "60 Forest" } else { "60 Memnite" });
        let (attractions, stickers) = (attractions.to_vec(), sheets[..stickers].to_vec());
        problems(&Deck { main, attractions, stickers, ..Deck::default() }, format)
    };
    let f = &Format::Constructed;
    assert!(of(&names[..10], 10, f).is_empty());
    let few = "an Attraction deck needs 10 cards and this one has 9";
    assert_eq!(of(&names[..9], 0, f), [few]);
    let twice = [&names[..10], &names[..1]].concat();
    let two = format!("2 {} in the Attraction deck, and there can be 1", names[0].name);
    assert_eq!(of(&twice, 0, f), [two]);
    assert_eq!(of(&[], 9, f), ["there have to be 10 sticker sheets and there are 9"]);
    let mut same = Deck { main: cards("60 Forest"), ..Deck::default() };
    same.stickers = [&sheets[..9], &sheets[..1]].concat();
    assert_eq!(problems(&same, f), ["each sticker sheet has to be different"]);
    // In limited play, three from the pool are enough, and they can be the same.
    let pair = [&names[..2], &names[..2]].concat();
    assert!(of(&pair, 3, &limited).is_empty());
    assert_eq!(of(&pair, 4, &limited), ["up to 3 sticker sheets are chosen, not 4"]);
    let few = "an Attraction deck needs 3 cards and this one has 2";
    let missing = |i: usize| format!("1 {} of the card pool isn't in the sideboard", names[i].name);
    let mut expected = vec![few.to_string(), missing(0), missing(1)];
    let mut found = of(&names[..2], 0, &limited);
    expected.sort();
    found.sort();
    assert_eq!(found, expected);
    let three = [&names[..1], &names[..1], &names[..1], &names[1..2], &names[1..2]].concat();
    assert_eq!(of(&three, 0, &limited), [format!("3 {}, and 2 in the card pool", names[0].name)]);
}

// ---- Commander ----

// [CR 702.124b, 903.5, 903.5a, 903.5b, 903.5f]
#[test]
fn commander_decks() {
    let f = &Format::Commander;
    led("Lead", "", f, &[]);
    led("Red Lead", "50 Mountain", f, &[]);
    led("Red Lead", "2 Hill Giant", f, &["2 Hill Giant, and there can be 1"]);
    led("Lead", "Lead", f, &["2 Lead, and there can be 1"]);
    let size = |main: &str, by: &str| {
        problems(&Deck { main: cards(main), commanders: leaders(by), ..Deck::default() }, f)
    };
    assert_eq!(size("98 Things", "Lead"), ["a deck needs 100 cards and this one has 99"]);
    assert_eq!(
        size("99 Things; Memnite", "Lead"),
        ["a deck can have no more than 100 cards and has 101"]
    );
    let two = "Pir, Imaginative Rascal; Toothy, Imaginary Friend";
    assert!(size("98 Things", two).is_empty());
    assert_eq!(size("99 Things", two), ["a deck can have no more than 100 cards and has 101"]);
    // A companion is the one card that may be outside the game.
    let none = "there are no sideboards, only a companion";
    let red = "Red Friend is Red, and the commander isn't";
    let sides = [("Small Friend", vec![]), ("Memnite", vec![none]), ("Red Friend", vec![red])];
    for (side, expected) in sides {
        let (main, commanders) = (cards("99 Things"), leaders("Lead"));
        let deck = Deck { main, commanders, sideboard: cards(side), ..Deck::default() };
        assert_eq!(problems(&deck, f), expected);
    }
}

// [CR 903.3, 903.3a, 903.12c]
#[test]
fn who_can_be_a_commander() {
    let f = &Format::Commander;
    for good in ["Lead", "Wagon", "Shuttle", "Grist, the Hunger Tide", "Freyalise, Llanowar's Fury"]
    {
        led(good, "", f, &[]);
        led(good, "", &Format::Brawl, &[]);
    }
    for bad in ["Station Nine", "Statue", "Memnite", "Raised by Giants"] {
        let no = format!("{bad} can't be a commander");
        led(bad, "", f, &[&no]);
        led(bad, "", &Format::Brawl, &[&no]);
    }
    led("Walker", "", f, &["Walker can't be a commander"]);
    led("Walker", "", &Format::Brawl, &[]);
    let none = Deck { main: cards("99 Things; Memnite"), ..Deck::default() };
    let one = "a deck has one commander, or two that go together, not 0";
    assert_eq!(problems(&none, f), [one]);
    let three = "a deck has one commander, or two that go together, not 3";
    led("Rograkh, Son of Rohgahh; Both; Red Lead", "", f, &[three]);
}

// [CR 702.124a, 702.124f, 702.124g, 702.124h, 702.124i, 702.124j, 702.124k, 702.124m]
#[test]
fn two_commanders() {
    let f = &Format::Commander;
    let friend = "Bjorna, Nightfall Alchemist";
    let rograkh = "Rograkh, Son of Rohgahh";
    let (pir, toothy) = ("Pir, Imaginative Rascal", "Toothy, Imaginary Friend");
    let (wilson, clara) = ("Wilson, Refined Grizzly", "Clara Oswald: Red");
    let good = [
        (rograkh, "The Prismatic Piper: Blue"),
        (rograkh, "Both"),
        (friend, "Another Friend"),
        (friend, "Both"),
        (pir, toothy),
        (wilson, "Raised by Giants"),
        (wilson, "Faceless One: Red"),
        ("Faceless One: Red", "Raised by Giants"),
        (clara, "The Doctor"),
    ];
    for (a, b) in good {
        led(&format!("{a}; {b}"), "", f, &[]);
        led(&format!("{b}; {a}"), "", f, &[]);
    }
    let bad = [
        ("Lead", "Red Lead"),
        // Each has to name the other one.
        ("Admirer", "Lead"),
        (rograkh, friend),
        (rograkh, "Lead"),
        (friend, "Survivor"),
        (pir, rograkh),
        (wilson, "Lead"),
        (wilson, rograkh),
        (clara, "The Human Doctor"),
        (clara, "Lead"),
    ];
    for (a, b) in bad {
        let name = |x: &str| x.split(": ").next().unwrap().to_string();
        let no = format!("{} and {} can't be commanders together", name(a), name(b));
        led(&format!("{a}; {b}"), "", f, &[&no]);
    }
    // Not twice the same one.
    let deck = Deck {
        main: cards("98 Things"),
        commanders: leaders(&format!("{pir}; {pir}")),
        ..Deck::default()
    };
    assert!(!problems(&deck, f).is_empty());
    // Faceless One chooses a Background, but doesn't need one.
    led("Faceless One: Red", "", f, &[]);
    // A Background needs a commander that chooses it.
    let no = [
        "Raised by Giants can't be a commander",
        "Raised by Giants and Lead can't be commanders together",
    ];
    led("Raised by Giants; Lead", "", f, &no);
}

// [CR 607.2p, 903.4b]
#[test]
fn choosing_a_color() {
    let f = &Format::Commander;
    led("The Prismatic Piper: Blue", "Unsummon; 5 Island", f, &[]);
    led("The Prismatic Piper", "", f, &["a color has to be chosen for The Prismatic Piper"]);
    led("Lead: Blue", "", f, &["no color is chosen for Lead"]);
    let no = "Unsummon is Blue, and the commander isn't";
    led("The Prismatic Piper: Red", "Unsummon", f, &[no]);
}

// [CR 903.5c, 903.5c#1, 903.5d, 903.5d#1]
#[test]
fn cards_have_to_fit_the_commander() {
    let f = &Format::Commander;
    let wort = "Wort, the Raidmother";
    led(wort, "Hill Giant; Runeclaw Bear; Memnite; Bosh, Iron Golem; 9 Forest; 9 Mountain", f, &[]);
    let no = |name: &str, colors: &str| format!("{name} is {colors}, and the commander isn't");
    led(wort, "Unsummon", f, &[&no("Unsummon", "Blue")]);
    // The back face counts, and so do basic land types.
    led(wort, "Civilized Scholar", f, &[&no("Civilized Scholar", "Blue")]);
    led(wort, "Island Forest", f, &[&no("Island Forest", "Blue")]);
    led(wort, "3 Swamp", f, &[&no("Swamp", "Black")]);
    led("Lead", "Forest", f, &[&no("Forest", "Green")]);
    led("Lead", "20 Wastes", f, &[]);
    // Two commanders count together. [CR 702.124c]
    led("Pir, Imaginative Rascal; Toothy, Imaginary Friend", "Unsummon; Runeclaw Bear", f, &[]);
}

// [CR 113.6n, 903.5e, 903.5e#1]
#[test]
fn commanders_that_break_the_rules() {
    let f = &Format::Commander;
    let seluma = "Seluma, Light of Aysen";
    led(seluma, "Red Angel; 5 Island; 5 Forest; Assault Griffin; Memnite", f, &[]);
    let no = |name: &str, colors: &str| format!("{name} is {colors}, and the commander isn't");
    led(seluma, "Red Shaman", f, &[&no("Red Shaman", "Red")]);
    led(seluma, "Island Forest", f, &[&no("Island Forest", "Blue and Green")]);
    // Only for a commander.
    led(
        "Lead",
        &format!("{seluma}; Red Angel"),
        f,
        &[&no("Red Angel", "Red"), &no(seluma, "White")],
    );
    // One more color, for some cards.
    let tolabow = "Tolabow, Loch Rascal";
    led(tolabow, "Lightning Bolt; Shock; Unsummon; 3 Swamp", f, &[]);
    led(tolabow, "Lightning Bolt; Terror", f, &["only one more color is allowed"]);
    led(tolabow, "Hill Giant", f, &[&no("Hill Giant", "Red")]);
    let large = |by: &str| {
        let main = cards("99 Things; Memnite");
        problems(&Deck { main, commanders: leaders(by), ..Deck::default() }, f).len()
    };
    assert_eq!((large("Endless Library"), large("Lead")), (0, 1));
}

// ---- Brawl and Commander Draft ----

// [CR 903.12d, 903.12e]
#[test]
fn brawl_decks() {
    let f = &Format::Brawl;
    led("Red Lead", "30 Mountain; Hill Giant", f, &[]);
    let main = cards("60 Things");
    let deck = Deck { main, commanders: leaders("Lead"), ..Deck::default() };
    assert_eq!(problems(&deck, f), ["a deck can have no more than 60 cards and has 61"]);
    // Without any colors, basic lands of one type are fine.
    led("Lead", "20 Forest; 5 Wastes", f, &[]);
    led("Lead", "20 Forest; Island", f, &["basic lands of only one type are allowed"]);
    led("Red Lead", "Island", f, &["Island is Blue, and the commander isn't"]);
}

// [CR 903.13e, 903.13f]
#[test]
fn commander_draft_decks() {
    let pool = cards("40 Hill Giant; Lead; Red Lead; Gold Lead; Runeclaw Bear");
    let after = |boosters: &[Boosters]| {
        let boosters = boosters.to_vec();
        Format::CommanderDraft { pool: pool.clone(), boosters }
    };
    let draft = |main: &str, by: &str, boosters: &[Boosters]| {
        let deck = Deck { main: cards(main), commanders: leaders(by), ..Deck::default() };
        problems(&deck, &after(boosters))
    };
    use Boosters::*;
    assert!(draft("40 Hill Giant; 19 Mountain", "Red Lead", &[]).is_empty());
    assert!(draft("40 Hill Giant; 50 Mountain", "Red Lead", &[]).is_empty());
    let few = "a deck needs 60 cards and this one has 59";
    assert_eq!(draft("40 Hill Giant; 18 Mountain", "Red Lead", &[]), [few]);
    let more = "41 Hill Giant, and 40 in the card pool";
    assert_eq!(draft("41 Hill Giant; 19 Mountain", "Red Lead", &[]), [more]);
    // These can be had for nothing, as commanders.
    let two = "The Prismatic Piper: Red; The Prismatic Piper: Blue";
    let lands = "40 Mountain; 40 Island";
    assert!(draft(lands, two, &[CommanderLegends]).is_empty());
    assert!(draft(lands, two, &[CommanderMasters]).is_empty());
    let none = "2 The Prismatic Piper, and 0 in the card pool";
    assert_eq!(draft(lands, two, &[]), [none]);
    assert_eq!(draft(lands, two, &[BattleForBaldursGate]), [none]);
    let one = "1 The Prismatic Piper, and 0 in the card pool";
    let main = "60 Mountain; The Prismatic Piper";
    assert_eq!(draft(main, "Red Lead", &[CommanderLegends]), [one]);
    let two = "Faceless One: Red; Faceless One: Blue";
    assert!(draft(lands, two, &[BattleForBaldursGate]).is_empty());
    assert_eq!(draft(lands, two, &[CommanderLegends]).len(), 1);
    // Up to one color counts as partner.
    assert!(draft("60 Mountain", "Lead; Red Lead", &[CommanderMasters]).is_empty());
    let apart = "Lead and Red Lead can't be commanders together";
    assert_eq!(draft("60 Mountain", "Lead; Red Lead", &[CommanderLegends]), [apart]);
    let apart = "Lead and Gold Lead can't be commanders together";
    assert_eq!(draft("60 Mountain", "Lead; Gold Lead", &[CommanderMasters]), [apart]);
}

// ---- The cards ----

// A spell that has gained conspire can be paid for that way. [CR 702.78a]
#[test]
fn wort_gives_conspire() {
    let s = Scenario::new().battlefield(A, "Wort, the Raidmother; Hill Giant; Mountain");
    let mut s = s.hand(A, "Lightning Bolt").start(A, Step::PrecombatMain);
    s.begin_cast(A, "Lightning Bolt").expects(A, Reason::OptionalCosts);
    let conspire = s.options()[0];
    s.choose(conspire).target(&["B"]).pay();
    assert!(s.tapped("Hill Giant") && s.tapped("Wort, the Raidmother"));
    // The copy, with the same target, and then the spell.
    s.pass().pass().target(&["B"]).resolve().resolve();
    assert_eq!(s.life(B), 14);
    assert!(s.game.stack().is_empty());
}

// [CR 903.5e]
#[test]
fn seluma_in_a_game() {
    let s = Scenario::new().battlefield(A, "Seluma, Light of Aysen").graveyard(A, "Serra Angel");
    let mut s = s.start(A, Step::BeginCombat);
    s.attack(&["Seluma, Light of Aysen"]);
    while s.decision().reason != Reason::Targets {
        s.pass_or_decline();
    }
    s.target(&["Serra Angel"]).resolve();
    assert_eq!(s.names(A, Zone::Battlefield).len(), 2);
}

// [CR 702.108a]
#[test]
fn tolabow_in_a_game() {
    let s =
        Scenario::new().battlefield(A, "Tolabow, Loch Rascal; Mountain").hand(A, "Lightning Bolt");
    let mut s = s.start(A, Step::PrecombatMain);
    s.cast_at(A, "Lightning Bolt", "B").pay().resolve();
    assert!(s.names(A, Zone::Battlefield).contains(&"Otter Token".to_string()));
}

// Each counts the others, and the Dwarves only those with the same controller. [CR 201.2]
#[test]
fn rats_and_dwarves() {
    let s = Scenario::new().battlefield(A, "2 Relentless Rats; 2 Seven Dwarves");
    let s = s.battlefield(B, "Relentless Rats; Seven Dwarves").start(A, Step::PrecombatMain);
    let size = |name: &str| s.game.chars(s.permanent(name)).power;
    assert_eq!((size("A's Relentless Rats#1"), size("B's Relentless Rats")), (Some(4), Some(4)));
    assert_eq!((size("A's Seven Dwarves#1"), size("B's Seven Dwarves")), (Some(3), Some(2)));
}
