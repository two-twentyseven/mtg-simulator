//! Rules questions, grouped by subject. Expected results come from the CR text.

mod abilities;
mod actions;
mod ante;
mod attractions;
mod auras;
mod banding;
mod basics;
mod battles;
mod bonding_keywords;
mod card_parts;
mod casting;
mod casting_keywords;
mod chance;
mod characteristics;
mod combat;
mod combat_corners;
mod combat_keywords;
mod commander;
mod conditional_combat;
mod copies;
mod corners;
mod costs;
mod counters;
mod crew_keywords;
mod damage;
mod decks;
mod declaring;
mod details;
mod doing;
mod dungeons;
mod ending;
mod ending_turns;
mod entering;
mod entering_combat;
mod entering_keywords;
mod examples;
mod face_down;
mod faces;
mod fine_points;
mod for_a_time;
mod frames;
mod gaps;
mod halves;
mod hidden_keywords;
mod insets;
mod interactions;
mod interface;
mod keeping;
mod keyword_costs;
mod keywords;
mod later_keywords;
mod layer_corners;
mod layers;
mod layout_examples;
mod leaving_corners;
mod leftovers;
mod libraries;
mod limits;
mod making;
mod mana;
mod markers;
mod meld_pairs;
mod melding;
mod mode_keywords;
mod multiplayer;
mod mutating;
mod names;
mod new_games;
mod newer;
mod newest_keywords;
mod odds;
mod outside;
mod paying_instead;
mod permissions;
mod phasing;
mod planes;
mod planeswalkers;
mod preparing;
mod preventing;
mod protecting;
mod ranges;
mod rare_keywords;
mod replaced_events;
mod replacing;
mod reviewed_cards;
mod reviewed_instances;
mod reviewed_keywords;
mod ring;
mod setup;
mod skipping;
mod spell_keywords;
mod spells;
mod stickers;
mod teams;
mod terms;
mod text;
mod tokens;
mod totals;
mod triggers;
mod turn_markers;
mod turning;
mod turns;
mod two_headed;
mod unnoticed;
mod upheaval;
mod x;
mod zones;

/// The examples in the documentation are the fixture cards of the same names.
#[test]
fn documented_cards() {
    let text = include_str!("../../../../docs/CARD_FORMAT.md");
    let mut n = 0;
    for part in text.split("```ron\n").skip(1) {
        let card = part.split("```").next().unwrap();
        let mut db = mtg_cards::CardDb::default();
        db.add_ron(&format!("[{card}]")).unwrap_or_else(|e| panic!("{e} in {card}"));
        for c in db.iter() {
            assert_eq!(Some(c), mtg_cards::CardDb::fixtures().get(&c.name));
            n += 1;
        }
    }
    assert_eq!(n, 12);
}

/// The tables of everyday phrases can be read as they are.
#[test]
fn documented_phrases() {
    let text = include_str!("../../../../docs/CARD_FORMAT.md");
    let two = "targets: [(what: [Type(Creature)]), (what: [Type(Creature)])]";
    let kinds = [
        ("abilities", "@".into(), 25),
        ("restrictions", "@".into(), 12),
        ("effects", format!("Spell({two}, effects: [@])"), 53),
        ("costs", "Activated(cost: [@], body: (effects: []))".into(), 9),
        ("triggers", "Triggered(when: @, body: (effects: []))".into(), 23),
        ("conditions", "Static(only_if: @, does: [])".into(), 12),
        ("numbers", "Spell(effects: [GainLife(who: You, amount: @)])".into(), 11),
        ("descriptions", "Static(what: [@], does: [])".into(), 16),
        ("durations", "Spell(effects: [Lasting(does: [], until: @)])".into(), 5),
    ];
    let mut wrong = vec![];
    for (kind, form, count) in kinds {
        let part = text.split(&format!("### Everyday {kind}\n")).nth(1).unwrap();
        let rows = part.split("\n##").next().unwrap().lines().filter(|l| l.ends_with("` |"));
        let mut n = 0;
        for row in rows.filter(|l| !l.starts_with("| Oracle")) {
            let written = row.rsplit("| `").next().unwrap().trim_end_matches("` |");
            let card = form.replace('@', written);
            let card = format!(r#"[(name: "X", types: [Creature], abilities: [{card}])]"#);
            if let Err(e) = mtg_cards::CardDb::default().add_ron(&card) {
                wrong.push(format!("{e}: {written}"));
            }
            n += 1;
        }
        if n != count {
            wrong.push(format!("{kind}: {n} rows"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// A misspelled field would otherwise change what a card does without anyone noticing.
#[test]
fn unknown_fields_are_refused() {
    for (field, ok) in [("or_else", true), ("otherwise", false)] {
        let card = format!(
            r#"[(name: "X", types: [Instant], abilities: [Spell(effects: [
                If(cond: Time(Day), then: [], {field}: [Draw(who: You)])])])]"#
        );
        let read = mtg_cards::CardDb::default().add_ron(&card);
        assert_eq!(read.is_ok(), ok, "{field}: {read:?}");
    }
}
// Only counters of the kind that the cost names will do. [CR 118.3, 602.2b]
#[test]
fn counters_of_another_kind_do_not_pay() {
    use mtg_cards::scenario::*;
    for (counters, able) in [("4 +1/+1", true), ("4 charge, 3 +1/+1", false)] {
        let s = Scenario::new().battlefield(A, &format!("Etched Oracle ({counters}); Island"));
        let s = s.start(A, Step::PrecombatMain);
        let oracle = s.permanent("Etched Oracle");
        let can = |c: &Choice| matches!(c, Choice::Activate { obj, .. } if *obj == oracle);
        assert_eq!(s.options().iter().any(can), able, "{counters}");
    }
}
// "For the first time each turn." [CR 603.2]
#[test]
fn flowerfoot_swordmaster() {
    use mtg_cards::scenario::*;
    let s = Scenario::new().battlefield(A, "Flowerfoot Swordmaster; 2 Forest");
    let mut s = s.hand(A, "2 Giant Growth").start(A, Step::PrecombatMain);
    for power in [5, 8] {
        s.cast_at(A, "Giant Growth", "Flowerfoot Swordmaster").resolve();
        while !s.stack().is_empty() {
            s.resolve();
        }
        assert_eq!(s.game.chars(s.permanent("Flowerfoot Swordmaster")).power, Some(power));
    }
}
mod conspiracies;
mod schemes;
mod second_look;
mod vanguards;
mod variant_corners;
mod worlds;
