//! Card definitions, as data, and the scenario language for testing with them.

pub mod scenario;

use mtg_engine::{card::CardDef, names::Reference, stickers::StickerSheet, types::Color};
use ron::extensions::Extensions;
use std::{collections::BTreeMap, sync::Arc, sync::LazyLock};

/// Cards by name.
#[derive(Clone, Default, Debug)]
pub struct CardDb(BTreeMap<Arc<str>, Arc<CardDef>>);

const FILES: &[(&str, &str)] = &[
    ("vanilla.ron", include_str!("../data/vanilla.ron")),
    ("examples.ron", include_str!("../data/examples.ron")),
    ("odds.ron", include_str!("../data/odds.ron")),
    ("ante.ron", include_str!("../data/ante.ron")),
    ("ring.ron", include_str!("../data/ring.ron")),
    ("rare_keywords.ron", include_str!("../data/rare_keywords.ron")),
    ("spell_keywords.ron", include_str!("../data/spell_keywords.ron")),
    ("hidden_keywords.ron", include_str!("../data/hidden_keywords.ron")),
    ("later_keywords.ron", include_str!("../data/later_keywords.ron")),
    ("newest_keywords.ron", include_str!("../data/newest_keywords.ron")),
    ("crew_keywords.ron", include_str!("../data/crew_keywords.ron")),
    ("mode_keywords.ron", include_str!("../data/mode_keywords.ron")),
    ("spells.ron", include_str!("../data/spells.ron")),
    ("permanents.ron", include_str!("../data/permanents.ron")),
    ("mana.ron", include_str!("../data/mana.ron")),
    ("combat.ron", include_str!("../data/combat.ron")),
    ("counters.ron", include_str!("../data/counters.ron")),
    ("costs.ron", include_str!("../data/costs.ron")),
    ("limits.ron", include_str!("../data/limits.ron")),
    ("auras.ron", include_str!("../data/auras.ron")),
    ("layers.ron", include_str!("../data/layers.ron")),
    ("copies.ron", include_str!("../data/copies.ron")),
    ("for_a_time.ron", include_str!("../data/for_a_time.ron")),
    ("text.ron", include_str!("../data/text.ron")),
    ("faces.ron", include_str!("../data/faces.ron")),
    ("insets.ron", include_str!("../data/insets.ron")),
    ("frames.ron", include_str!("../data/frames.ron")),
    ("halves.ron", include_str!("../data/halves.ron")),
    ("turning.ron", include_str!("../data/turning.ron")),
    ("names.ron", include_str!("../data/names.ron")),
    ("preparing.ron", include_str!("../data/preparing.ron")),
    ("melding.ron", include_str!("../data/melding.ron")),
    ("mutating.ron", include_str!("../data/mutating.ron")),
    ("face_down.ron", include_str!("../data/face_down.ron")),
    ("keeping.ron", include_str!("../data/keeping.ron")),
    ("keywords.ron", include_str!("../data/keywords.ron")),
    ("banding.ron", include_str!("../data/banding.ron")),
    ("combat_keywords.ron", include_str!("../data/combat_keywords.ron")),
    ("entering_keywords.ron", include_str!("../data/entering_keywords.ron")),
    ("bonding_keywords.ron", include_str!("../data/bonding_keywords.ron")),
    ("casting_keywords.ron", include_str!("../data/casting_keywords.ron")),
    ("phasing.ron", include_str!("../data/phasing.ron")),
    ("protecting.ron", include_str!("../data/protecting.ron")),
    ("replacing.ron", include_str!("../data/replacing.ron")),
    ("entering.ron", include_str!("../data/entering.ron")),
    ("skipping.ron", include_str!("../data/skipping.ron")),
    ("making.ron", include_str!("../data/making.ron")),
    ("actions.ron", include_str!("../data/actions.ron")),
    ("libraries.ron", include_str!("../data/libraries.ron")),
    ("dungeons.ron", include_str!("../data/dungeons.ron")),
    ("ending.ron", include_str!("../data/ending.ron")),
    ("restarting.ron", include_str!("../data/restarting.ron")),
    ("parts.ron", include_str!("../data/parts.ron")),
    ("attractions.ron", include_str!("../data/attractions.ron")),
    ("teams.ron", include_str!("../data/teams.ron")),
    ("chance.ron", include_str!("../data/chance.ron")),
    ("stickers.ron", include_str!("../data/stickers.ron")),
    ("terms.ron", include_str!("../data/terms.ron")),
    ("leftovers.ron", include_str!("../data/leftovers.ron")),
    ("multiplayer.ron", include_str!("../data/multiplayer.ron")),
    ("commander.ron", include_str!("../data/commander.ron")),
    ("casual.ron", include_str!("../data/casual.ron")),
    ("planes.ron", include_str!("../data/planes.ron")),
];

static FIXTURES: LazyLock<CardDb> = LazyLock::new(|| {
    let mut db = CardDb::default();
    for (file, text) in FILES {
        db.add_ron(text).unwrap_or_else(|e| panic!("{file}: {e}"));
    }
    db
});

static SHEETS: LazyLock<BTreeMap<Arc<str>, Arc<StickerSheet>>> = LazyLock::new(|| {
    let all: Vec<StickerSheet> = options()
        .from_str(include_str!("../data/sheets.ron"))
        .unwrap_or_else(|e| panic!("sheets.ron: {e}"));
    all.into_iter().map(|s| (s.name.clone(), Arc::new(s))).collect()
});

/// The sticker sheets that come with this crate, by name. [CR 123.2]
pub fn sticker_sheets() -> &'static BTreeMap<Arc<str>, Arc<StickerSheet>> {
    &SHEETS
}

fn options() -> ron::Options {
    ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES)
}

static REFERENCE: LazyLock<Reference> = LazyLock::new(|| Reference::new(FIXTURES.iter().cloned()));

impl CardDb {
    /// The cards that come with this crate, as those that players can name. [CR 108.1, 201.4]
    pub fn reference() -> Reference {
        REFERENCE.clone()
    }
    /// The cards that come with this crate.
    pub fn fixtures() -> &'static CardDb {
        &FIXTURES
    }

    /// Add a RON list of card definitions. `Some(...)` may be left out.
    pub fn add_ron(&mut self, text: &str) -> Result<(), String> {
        let cards: Vec<CardDef> = options().from_str(text).map_err(|e| e.to_string())?;
        for c in cards {
            let name = c.name.clone();
            if self.0.insert(name.clone(), Arc::new(c)).is_some() {
                return Err(format!("{name} is defined twice"));
            }
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Arc<CardDef>> {
        self.0.get(name)
    }

    /// The same, also for an Attraction with these numbers lit up: "Fortune Teller (2 4 6)".
    /// There has to be one like that. Or for a card with these colors circled, which have to be
    /// given: "Cryptic Spires (W U)". [CR 207.5, 718.1]
    pub fn find(&self, name: &str) -> Option<Arc<CardDef>> {
        if let Some(c) = self.get(name) {
            return (c.circles == 0).then(|| c.clone());
        }
        let (name, lights) = name.strip_suffix(')')?.split_once(" (")?;
        if let Some(c) = self.get(name).filter(|c| c.circles > 0) {
            let color = |l: &str| {
                <Color as mtg_engine::types::Flag>::ALL
                    .iter()
                    .copied()
                    .find(|c| l == c.letter().to_string())
            };
            let mut circled: Vec<_> = lights.split(' ').map(color).collect::<Option<_>>()?;
            circled.sort();
            circled.dedup();
            let right = circled.len() == c.circles;
            return right.then(|| Arc::new(CardDef { circled, ..(**c).clone() }));
        }
        let lights: Vec<u8> = lights.split(' ').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let c = self.get(name).filter(|c| c.lights.contains(&lights))?;
        Some(Arc::new(CardDef { lights: vec![lights], ..(**c).clone() }))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<CardDef>> {
        self.0.values()
    }

    /// Cards for a decklist of counts and names.
    pub fn deck(&self, list: &[(usize, &str)]) -> Result<Vec<Arc<CardDef>>, String> {
        let mut out = vec![];
        for (n, name) in list {
            let c = self.find(name).ok_or_else(|| match self.get(name) {
                Some(c) => {
                    format!("{name:?} needs {} colors to circle, as in \"{name} (W U)\"", c.circles)
                }
                None => format!("unknown card {name:?}"),
            })?;
            out.extend(std::iter::repeat_n(c, *n));
        }
        Ok(out)
    }
}
