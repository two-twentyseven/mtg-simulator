//! Random games with every promise checked, and statistics against exact values.

use mtg_cards::CardDb;
use mtg_engine::{
    Leader,
    card::CardDef,
    commanders::CommanderGame,
    drafts::{DraftNote, Noted},
    event::Event,
    planes::PlanarDecks,
    state::*,
    types::{CardType, Color, PlayerId},
};
use mtg_sim::{AgentKind, Matchup, Outcome, check, run::play};
use rayon::prelude::*;
use std::{collections::BTreeSet, sync::Arc};

/// Much of the time goes to small allocations, and this is quicker at them.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const BEARS: &[(usize, &str)] =
    &[(17, "Forest"), (12, "Runeclaw Bear"), (11, "Centaur Courser"), (4, "Dryad Arbor")];
const ALL: &[(usize, &str)] = &[
    (5, "Plains"),
    (4, "Mountain"),
    (4, "Forest"),
    (2, "Island"),
    (2, "Swamp"),
    (4, "Memnite"),
    (3, "Phyrexian Walker"),
    (4, "Savannah Lions"),
    (4, "Watchwolf"),
    (4, "Goblin Piker"),
    (2, "Hill Giant"),
    (1, "Fusion Elemental"),
    (3, "Walking Corpse"),
];

// Every fixture card with an ability is in one of these decks. Those that need
// several colors rely on City of Brass, Manalith, and the like.
const BLUE_RED: &[(usize, &str)] = &[
    (7, "Island"),
    (2, "Boomerang"),
    (7, "Mountain"),
    (3, "City of Brass"),
    (1, "Lightning Bolt"),
    (1, "Shock"),
    (1, "Lava Spike"),
    (1, "Divination"),
    (1, "Unsummon"),
    (2, "Counterspell"),
    (1, "Stifle"),
    (1, "Mana Leak"),
    (1, "Bone to Ash"),
    (1, "Fissure Vent"),
    (1, "Vision Skeins"),
    (1, "Arc Trail"),
    (1, "Arc Lightning"),
    (1, "Electrolyze"),
    (1, "Brainstorm"),
    (1, "Blaze"),
    (1, "Rolling Thunder"),
    (1, "Clash of Wills"),
    (1, "Izzet Charm"),
    (1, "Cryptic Command"),
    (1, "Mystic Confluence"),
    (2, "Twincast"),
    (1, "Redirect"),
    (1, "Deflection"),
    (1, "Fling"),
    (1, "Cathartic Reunion"),
    (1, "Fireblast"),
    (1, "Force of Will"),
    (1, "Gut Shot"),
    (1, "Flame Javelin"),
    (2, "Prodigal Pyromancer"),
    (1, "Mogg Fanatic"),
    (1, "Grim Lavamancer"),
    (1, "Cinder Elemental"),
    (1, "Strionic Resonator"),
    (1, "Flametongue Kavu"),
    (1, "Guttersnipe"),
    (2, "Phantasmal Bear"),
    (1, "Dahar Master"),
    (1, "Springleaf Drum"),
    (2, "Wind Drake"),
    (1, "Raging Goblin"),
    (2, "Spellskite"),
];
const WHITE_BLACK_GREEN: &[(usize, &str)] = &[
    (4, "Plains"),
    (5, "Swamp"),
    (3, "Forest"),
    (2, "Snow-Covered Forest"),
    (2, "City of Brass"),
    (1, "Wasteland"),
    (1, "Wastes"),
    (2, "Llanowar Elves"),
    (1, "Sol Ring"),
    (1, "Manalith"),
    (1, "Blood Pet"),
    (1, "Chromatic Sphere"),
    (1, "Salvaged Manaworker"),
    (1, "Vernal Bloom"),
    (1, "Angel's Mercy"),
    (1, "Night's Whisper"),
    (1, "Murder"),
    (1, "Day of Judgment"),
    (1, "Disenchant"),
    (1, "Raise Dead"),
    (1, "Swords to Plowshares"),
    (1, "Vindicate"),
    (1, "Agonizing Syphon"),
    (1, "Mind Rot"),
    (1, "Cruel Edict"),
    (1, "Innocent Blood"),
    (1, "Hex"),
    (1, "Altar's Reap"),
    (1, "Cloudshift"),
    (1, "Liberate"),
    (1, "Icehide Golem"),
    (1, "Golgari Longlegs"),
    (1, "Kor Sanctifiers"),
    (1, "Greed"),
    (1, "Westfold Rider"),
    (1, "Reassembling Skeleton"),
    (1, "Elvish Visionary"),
    (2, "Soul Warden"),
    (1, "Blood Artist"),
    (1, "Phyrexian Arena"),
    (1, "Howling Mine"),
    (1, "Test of Endurance"),
    (1, "Emperor Crocodile"),
    (1, "Underworld Dreams"),
    (1, "Sanguine Bond"),
    (1, "Vicious Conquistador"),
    (1, "Agate-Blade Assassin"),
    (1, "Journey to Nowhere"),
    (2, "Oblivion Ring"),
    (1, "Faceless Butcher"),
    (1, "Giant Spider"),
    (1, "King Cheetah"),
    (1, "Serra Angel"),
    (1, "Wall of Wood"),
    (2, "Strict Proctor"),
    (1, "Morbid Opportunist"),
    (1, "Ancient Cornucopia"),
    (1, "Dawnglow Infusion"),
];

const COUNTERS: &[(usize, &str)] = &[
    (3, "Plains"),
    (3, "Island"),
    (3, "Swamp"),
    (5, "Mountain"),
    (5, "Forest"),
    (4, "Aether Hub"),
    (3, "City of Brass"),
    (1, "Battlegrowth"),
    (2, "Devoted Druid"),
    (1, "Fate Transfer"),
    (2, "Bioshift"),
    (1, "Ajani's Pridemate"),
    (1, "Exemplar of Light"),
    (2, "Coretapper"),
    (2, "Power Conduit"),
    (1, "Ion Storm"),
    (1, "Buzzard-Wasp Colony"),
    (2, "Prologue to Phyresis"),
    (1, "Leeches"),
    (1, "Tune the Narrative"),
    (2, "Pili-Pala"),
    (1, "Dragon Fodder"),
    (1, "Gelatinous Genesis"),
    (1, "Doomed Traveler"),
    (1, "Bitterblossom"),
    (1, "Dire Fleet Hoarder"),
    (1, "Mintstrosity"),
    (1, "Gild"),
    (1, "Thraben Inspector"),
    (1, "Blood Servitor"),
    (1, "Crustacean Commando"),
    (1, "Tenured Tethermage"),
    (1, "Hansk, Slayer Zealot"),
    (1, "Death to Our Enemies"),
    (3, "Isamaru, Hound of Konda"),
    (2, "Chandra Nalaar"),
    (2, "Professor Dellian Fel"),
];

const MANA: &[(usize, &str)] = &[
    (3, "Plains"),
    (3, "Island"),
    (3, "Swamp"),
    (3, "Mountain"),
    (4, "Forest"),
    (2, "Snow-Covered Forest"),
    (2, "Wastes"),
    (2, "Meteor Crater"),
    (2, "Exotic Orchard"),
    (2, "Reflecting Pool"),
    (2, "Gwenna, Eyes of Gaea"),
    (2, "Food Chain"),
    (2, "High Tide"),
    (2, "Mana Flare"),
    (2, "Pyromancer's Goggles"),
    (2, "Doubling Cube"),
    (2, "Viridian Joiner"),
    (1, "Gilded Lotus"),
    (3, "Drain Power"),
    (2, "Null Elemental Blast"),
    (1, "Infernal Contract"),
    (2, "Typhoid Rats"),
    (2, "Prodigal Sorcerer"),
    (2, "Zaxara, the Exemplary"),
    (2, "Omnispell Adept"),
    (3, "Shock"),
    (3, "Gelatinous Genesis"),
    (3, "Memnite"),
    (2, "Raging Goblin"),
    (2, "Pili-Pala"),
];

const LIBRARIES: &[(usize, &str)] = &[
    (7, "Forest"),
    (9, "Island"),
    (5, "Swamp"),
    (2, "Evolving Wilds"),
    (2, "Rampant Growth"),
    (2, "Lay of the Land"),
    (2, "Diabolic Tutor"),
    (2, "Worldly Tutor"),
    (1, "Vampiric Tutor"),
    (1, "Selective Memory"),
    (1, "Bribery"),
    (2, "Extract"),
    (2, "Splinter"),
    (2, "Veteran Explorer"),
    (2, "Loaming Shaman"),
    (1, "Timetwister"),
    (1, "Delirium Skeins"),
    (2, "Cosi's Trickster"),
    (1, "Millstone"),
    (2, "Deranged Assistant"),
    (2, "Peek"),
    (2, "Mulch"),
    (2, "Telepathy"),
    (1, "Crucible of Worlds"),
    (2, "Courser of Kruphix"),
    (1, "Future Sight"),
    (2, "Leyline of Anticipation"),
    (2, "Chancellor of the Tangle"),
    (1, "Lithoform Engine"),
    (2, "Farmer Cotton"),
    (2, "Sami's Curiosity"),
    (2, "Excavation Explosion"),
    (4, "Plains"),
    (3, "Mountain"),
    (1, "Sol Ring"),
    (1, "Shock"),
];

const PERMISSIONS: &[(usize, &str)] = &[
    (6, "Forest"),
    (6, "Plains"),
    (6, "Island"),
    (4, "Swamp"),
    (4, "Mountain"),
    (2, "Leonin Arbiter"),
    (3, "Path to Exile"),
    (2, "Rampant Growth"),
    (3, "Asmoranomardicadaistinaculdacar"),
    (3, "The Underworld Cookbook"),
    (2, "Vizier of the Menagerie"),
    (2, "Exploration"),
    (2, "Chromatic Orrery"),
    (2, "Emiel the Blessed"),
    (3, "Rebound"),
    (3, "Turn Aside"),
    (2, "Reflective Golem"),
    (2, "Dire Undercurrents"),
    (2, "El-Hajjâj"),
    (3, "Shock"),
    (2, "Millstone"),
    (2, "Memnite"),
];

const TRIGGERS: &[(usize, &str)] = &[
    (7, "Mountain"),
    (6, "Swamp"),
    (5, "Forest"),
    (5, "Plains"),
    (2, "City of Brass"),
    (3, "Knight of Autumn"),
    (3, "Panharmonicon"),
    (2, "Isshin, Two Heavens as One"),
    (3, "Mayhem Devil"),
    (2, "Multani's Presence"),
    (3, "Cuombajj Witches"),
    (3, "Lion's Eye Diamond"),
    (2, "Volcanic Offering"),
    (2, "Agate-Blade Assassin"),
    (2, "Innocent Blood"),
    (2, "Mogg Fanatic"),
    (2, "Elvish Visionary"),
    (2, "Soul Warden"),
    (2, "Lithoform Engine"),
    (2, "Null Elemental Blast"),
    (3, "Banisher Priest"),
    (3, "Brain Maggot"),
    (3, "Thunderscape Battlemage"),
    (2, "Food Chain"),
    (2, "Warped Devotion"),
    (2, "Virtue's Ruin"),
    (3, "Dark Ritual"),
    (2, "Gaea's Cradle"),
    (3, "Squee, the Immortal"),
    (3, "Villainous Wealth"),
];

const EXES: &[(usize, &str)] = &[
    (9, "Mountain"),
    (8, "Island"),
    (5, "Forest"),
    (2, "Swamp"),
    (3, "Squee, Goblin Nabob"),
    (3, "Narcomoeba"),
    (3, "Elvish Spirit Guide"),
    (3, "Tuktuk the Explorer"),
    (2, "Dark Confidant"),
    (2, "Bargaining Table"),
    (2, "Reflecting Mirror"),
    (2, "Well of Lost Dreams"),
    (2, "Flameblast Dragon"),
    (1, "Soothsaying"),
    (3, "Flash"),
    (3, "Storm King's Thunder"),
    (3, "Shock"),
    (2, "Fling"),
    (2, "Millstone"),
    (2, "Dawnglow Infusion"),
];

const AURAS: &[(usize, &str)] = &[
    (8, "Forest"),
    (6, "Plains"),
    (5, "Swamp"),
    (3, "Island"),
    (4, "Wild Growth"),
    (2, "Reverent Silence"),
    (2, "Elemental Resonance"),
    (2, "Spreading Algae"),
    (2, "Death Watch"),
    (2, "Curse of Thirst"),
    (2, "Curse of the Bloody Tome"),
    (3, "Spirit Loop"),
    (2, "Murder Investigation"),
    (3, "Gift of Immortality"),
    (2, "Crown of the Ages"),
    (2, "Replenish"),
    (2, "Millstone"),
    (4, "Memnite"),
    (3, "Spined Thopter"),
    (3, "Watchwolf"),
    (2, "Murder"),
    (2, "Day of Judgment"),
    (2, "Reassembling Skeleton"),
];

const LIMITS: &[(usize, &str)] = &[
    (6, "Plains"),
    (8, "Island"),
    (6, "Swamp"),
    (5, "Mountain"),
    (4, "Forest"),
    (1, "Gilded Lotus"),
    (2, "Sol Ring"),
    (1, "Rule of Law"),
    (2, "Standstill"),
    (1, "Null Rod"),
    (1, "Damping Matrix"),
    (2, "Lavinia, Azorius Renegade"),
    (2, "Last Word"),
    (2, "Necrologia"),
    (2, "Quick Sliver"),
    (2, "Metallic Sliver"),
    (3, "Silver Scrutiny"),
    (2, "Ghitu Fire"),
    (1, "Platinum Emperion"),
    (2, "Soul Conduit"),
    (1, "Blessed Wind"),
    (2, "Spirit of the Labyrinth"),
    (2, "Windrider Wizard"),
    (1, "Platinum Angel"),
    (2, "Near-Death Experience"),
    (1, "Triskaidekaphobia"),
    (2, "Shock"),
    (1, "Omnispell Adept"),
];

const COSTS: &[(usize, &str)] = &[
    (4, "Plains"),
    (6, "Island"),
    (4, "Swamp"),
    (5, "Mountain"),
    (4, "Forest"),
    (2, "Thorn of Amethyst"),
    (2, "Alabaster Leech"),
    (2, "Suppression Field"),
    (1, "Trinisphere"),
    (2, "Terror of the Peaks"),
    (2, "Dragon's Prey"),
    (2, "Nature's Panoply"),
    (2, "Helm of Awakening"),
    (2, "Goblin Electromancer"),
    (3, "Edgewalker"),
    (2, "Training Grounds"),
    (2, "Cryptic Serpent"),
    (2, "Luminous Rebuke"),
    (2, "Ertai's Scorn"),
    (2, "Fireblast"),
    (2, "Fling"),
    (1, "Omnispell Adept"),
    (2, "Pili-Pala"),
    (2, "Salvaged Manaworker"),
    (2, "Prodigal Sorcerer"),
];

const EVASION: &[(usize, &str)] = &[
    (2, "Plains"),
    (5, "Island"),
    (5, "Swamp"),
    (6, "Mountain"),
    (5, "Forest"),
    (2, "Boggart Brute"),
    (2, "Dauthi Slayer"),
    (2, "Severed Legion"),
    (2, "Bladetusk Boar"),
    (2, "Furtive Homunculus"),
    (2, "Shu Cavalry"),
    (2, "Zodiac Monkey"),
    (2, "Bouncing Beebles"),
    (2, "Dread Warlock"),
    (2, "Stalking Tiger"),
    (2, "Elvish Archers"),
    (2, "Boros Swiftblade"),
    (2, "Stomper Cub"),
    (2, "Lone Wolf"),
    (1, "Panglacial Wurm"),
    (2, "Icy Manipulator"),
    (2, "Heartwood Dryad"),
    (2, "Wall of Diffusion"),
    (2, "Gravecrawler"),
    (1, "Lure"),
];

const ATTACKS: &[(usize, &str)] = &[
    (8, "Plains"),
    (4, "Island"),
    (4, "Swamp"),
    (6, "Mountain"),
    (4, "Forest"),
    (2, "Relentless Assault"),
    (1, "Aurelia, the Warleader"),
    (2, "Paradox Haze"),
    (1, "Obeka, Splitter of Seconds"),
    (2, "Skyknight Vanguard"),
    (2, "Preeminent Captain"),
    (2, "Flash Foliage"),
    (2, "Aetherplasm"),
    (2, "Curtain of Light"),
    (2, "Reconnaissance"),
    (1, "Labyrinth of Skophos"),
    (2, "Portal Mage"),
    (2, "Search Party Captain"),
    (2, "Military Intelligence"),
    (2, "Akki Ronin"),
    (2, "Curse of Shallow Graves"),
    (2, "Loyal Sentry"),
    (2, "Pride Guardian"),
    (2, "Somberwald Vigilante"),
    (2, "Deepwood Tantiv"),
    (1, "Guiltfeeder"),
    (2, "Trap Runner"),
    (1, "Time Walk"),
    (1, "Time Warp"),
    (2, "Flame Spill"),
    (2, "Ram Through"),
    (2, "Razor Rings"),
    (2, "Carth the Lion"),
    (1, "Chandra Nalaar"),
    (2, "Circling Vultures"),
];
const REQUIREMENTS: &[(usize, &str)] = &[
    (7, "Plains"),
    (5, "Island"),
    (1, "Swamp"),
    (6, "Mountain"),
    (5, "Forest"),
    (2, "Bonded Construct"),
    (2, "Ember Beast"),
    (2, "Okk"),
    (2, "Juggernaut"),
    (2, "Razorgrass Screen"),
    (2, "Gaea's Protector"),
    (2, "Curse of the Nightly Hunt"),
    (2, "Prized Unicorn"),
    (2, "Trove of Temptation"),
    (2, "Propaganda"),
    (2, "Archangel of Tithes"),
    (2, "Palace Guard"),
    (2, "High Ground"),
    (2, "Rolling Stones"),
    (1, "Lure"),
    (1, "Silent Arbiter"),
    (1, "Crawlspace"),
    (1, "Sea Serpent"),
    (1, "Void Winnower"),
    (1, "Norn's Annex"),
    (2, "Memnite"),
];

const FOR_A_TIME: &[(usize, &str)] = &[
    (5, "Island"),
    (4, "Swamp"),
    (4, "Forest"),
    (5, "City of Brass"),
    (2, "Falter"),
    (1, "Silence"),
    (2, "Explore"),
    (1, "Enter the Infinite"),
    (1, "Spellbook"),
    (2, "Thought Devourer"),
    (2, "Gnat Miser"),
    (2, "Insist"),
    (2, "Quicken"),
    (2, "Kaza, Roil Chaser"),
    (2, "Rise from the Grave"),
    (1, "Counterspell"),
    (2, "Runeclaw Bear"),
];
const TEXT: &[(usize, &str)] = &[
    (6, "Island"),
    (2, "Swamp"),
    (2, "Mountain"),
    (6, "City of Brass"),
    (1, "Dryad Arbor"),
    (2, "Magical Hack"),
    (2, "Sleight of Mind"),
    (2, "Artificial Evolution"),
    (2, "Crystal Spray"),
    (1, "New Blood"),
    (2, "Exchange of Words"),
    (2, "Volrath's Shapeshifter"),
    (2, "Witness Protection"),
    (1, "Karma"),
    (1, "Deathmark"),
    (2, "Goblin King"),
    (2, "Krenko's Command"),
    (1, "Olivia Voldaren"),
    (1, "Tarmogoyf"),
];
const FACE_DOWN: &[(usize, &str)] = &[
    (8, "City of Brass"),
    (8, "Forest"),
    (8, "Plains"),
    (4, "Swamp"),
    (2, "Zoetic Cavern"),
    (2, "Grinning Demon"),
    (2, "Branchsnap Lorian"),
    (1, "Wandering Ones"),
    (2, "Exalted Angel"),
    (2, "Warbreak Trumpeter"),
    (2, "Master of the Veil"),
    (1, "Lumithread Field"),
    (2, "Dermoplasm"),
    (2, "Ainok Survivalist"),
    (2, "Salt Road Ambushers"),
    (1, "Secret Plans"),
    (1, "Dream Chisel"),
    (2, "Break Open"),
    (1, "Aven Soulgazer"),
    (3, "Soul Summons"),
    (2, "Reality Shift"),
    (2, "Hauntwoods Shrieker"),
    (1, "Yedora, Grave Gardener"),
    (2, "Bane Alley Broker"),
    (1, "Control Magic"),
    (1, "Vizier of the Menagerie"),
    (1, "Cytoshape"),
    (1, "Mirrorweave"),
];
/// Legendary sorceries, tokens of cards, and cards about old expansions. CR 2, 4.
const PARTS: &[(usize, &str)] = &[
    (14, "City of Brass"),
    (4, "Seat of the Synod"),
    (4, "Forest"),
    (2, "Urza's Ruinous Blast"),
    (3, "Oust"),
    (3, "Tarmogoyf"),
    (3, "Disa the Restless"),
    (3, "Gutter Grime"),
    (3, "Gift of Doom"),
    (1, "City in a Bottle"),
    (2, "Golgothian Sylex"),
    (2, "Apocalypse Chime"),
    (2, "Millstone"),
    (2, "Sorceress Queen"),
    (3, "Skithiryx, the Blight Dragon"),
    (3, "The Ever-Changing 'Dane"),
    (3, "Kodama's Reach"),
    (3, "Glacial Ray"),
    (3, "Assault"),
    (3, "Akki Lavarunner"),
    (3, "Encouraging Aviator"),
];
/// Coins and dice. CR 705, 706.
const CHANCE: &[(usize, &str)] = &[
    (18, "City of Brass"),
    (2, "Stitch in Time"),
    (2, "Krark's Thumb"),
    (3, "Tavern Scoundrel"),
    (3, "Mana Crypt"),
    (2, "Edgar, King of Figaro"),
    (2, "Goblin Assassin"),
    (2, "Ral Zarek"),
    (2, "Mirror March"),
    (2, "Ancient Copper Dragon"),
    (3, "Pixie Guide"),
    (2, "Brazen Dwarf"),
    (3, "Vexing Puzzlebox"),
    (2, "Hoarding Ogre"),
    (2, "Delina, Wild Mage"),
    (2, "Diviner's Portent"),
    (3, "Chicken Egg"),
    (3, "Celebr-8000"),
    (3, "Centaur of Attention"),
    (3, "Night Shift of the Living Dead"),
    (3, "Xenosquirrels"),
];
const VISITING: &[(usize, &str)] = &[
    (18, "City of Brass"),
    (4, "Step Right Up"),
    (4, "Complaints Clerk"),
    (4, "\"Lifetime\" Pass Holder"),
    (3, "Line Cutter"),
    (4, "Monitor Monitor"),
    (4, "Draconian Gate-Bot"),
    (3, "Black Hole"),
    (3, "Motion Sickness"),
    (3, "Clone"),
    (3, "Pixie Guide"),
    (3, "Disenchant"),
];
// Cards that are never in a deck. Each has a place of its own in the variant it is for.
const VANGUARDS: &[(usize, &str)] = &[
    (1, "Gerrard"),
    (1, "Ertai"),
    (1, "Barrin"),
    (1, "Hanna"),
    (1, "Crovax"),
    (1, "Chronatog Avatar"),
];
const SCHEMES: &[(usize, &str)] = &[
    (2, "Behold the Power of Destruction"),
    (2, "Look Skyward and Despair"),
    (2, "Roots of All Evil"),
    (1, "The Iron Guardian Stirs"),
    (2, "This World Belongs to Me"),
    (2, "Tooth, Claw, and Tail"),
    (2, "There Is No Refuge"),
    (1, "I Delight in Your Convulsions"),
    (1, "Time Bends to My Will"),
    (2, "Plots That Span Centuries"),
    (2, "The Very Soil Shall Shake"),
    (2, "My Laughter Echoes"),
];
const PLANES: &[(usize, &str)] = &[
    (1, "Academy at Tolaria West"),
    (1, "Shiv"),
    (1, "Bloodhill Bastion"),
    (1, "Fields of Summer"),
    (1, "Goldmeadow"),
    (1, "Krosa"),
    (1, "Lethe Lake"),
    (1, "Naar Isle"),
    (1, "Panopticon"),
    (1, "Sanctum of Serra"),
    (1, "Eloren Wilds"),
    (1, "Aretopolis"),
    (1, "Pools of Becoming"),
    (1, "Stairs to Infinity"),
    (1, "Mutual Epiphany"),
    (1, "Planewide Disaster"),
    (1, "Interplanar Tunnel"),
    (1, "Spatial Merging"),
    (1, "Chaotic Aether"),
    (1, "Reality Shaping"),
];
/// Things to spend mana on besides the planar die.
const ROLLING: &[(usize, &str)] = &[
    (12, "Mountain"),
    (12, "Forest"),
    (8, "Runeclaw Bear"),
    (8, "Lightning Bolt"),
    (4, "Fractured Powerstone"),
    (4, "Giant Growth"),
    (4, "Hill Giant"),
    (4, "Llanowar Elves"),
    (4, "Shivan Dragon"),
];
// Played for ante, with cards from a draft.
const WAGERS: &[(usize, &str)] = &[
    (6, "Swamp"),
    (5, "Mountain"),
    (4, "Forest"),
    (5, "Plains"),
    (6, "Island"),
    (2, "Contract from Below"),
    (2, "Demonic Attorney"),
    (4, "Jeweled Bird"),
    (3, "Darkpact"),
    (2, "Rebirth"),
    (3, "Bronze Tablet"),
    (3, "Tempest Efreet"),
    (2, "Arcane Savant"),
    (2, "Caller of the Untamed"),
    (2, "Volatile Chimera"),
    (2, "Lurking Automaton"),
    (2, "Garbage Fire"),
    (2, "Regicide"),
    (2, "Noble Banneret"),
    (2, "Paliano Vanguard"),
    (2, "Smuggler Captain"),
    (4, "Runeclaw Bear"),
];
const CONSPIRACIES: &[(usize, &str)] = &[
    (1, "Power Play"),
    (1, "Advantageous Proclamation"),
    (1, "Weight Advantage"),
    (2, "Brago's Favor"),
    (2, "Immediate Action"),
    (1, "Iterative Analysis"),
    (2, "Summoner's Bond"),
];
const ATTRACTIONS: &[(usize, &str)] = &[
    (1, "Balloon Stand"),
    (1, "Bumper Cars (3 5 6)"),
    (1, "Clown Extruder (5 6)"),
    (1, "Concession Stand (3 6)"),
    (1, "Foam Weapons Kiosk (4 6)"),
    (1, "Fortune Teller (2 4 6)"),
    (1, "Haunted House"),
    (1, "Information Booth (5 6)"),
    (1, "Kiddie Coaster (3 4 6)"),
    (1, "Merry-Go-Round (5 6)"),
    (1, "Pick-a-Beeble (4 5 6)"),
    (1, "Roller Coaster"),
    (1, "Spinny Ride (2 5 6)"),
    (1, "Trash Bin (3 6)"),
];
const TERMS: &[(usize, &str)] = &[
    (22, "City of Brass"),
    (1, "Nykthos, Shrine to Nyx"),
    (2, "Gray Merchant of Asphodel"),
    (1, "Purphoros, God of the Forge"),
    (2, "Altar of the Pantheon"),
    (2, "Archpriest of Iona"),
    (1, "Stick Together"),
    (2, "Cabal Paladin"),
    (2, "Envoy of the Ancestors"),
    (2, "Akki Ember-Keeper"),
    (1, "Cut Short"),
    (2, "Ruin-Lurker Bat"),
    (1, "The Mycotyrant"),
    (1, "Shoot the Sheriff"),
    (2, "At Knifepoint"),
    (1, "Mjölnir, Hammer of Thor"),
    (2, "Blood Hustler"),
    (2, "Omenport Vigilante"),
    (2, "Forsaken Miner"),
    (2, "Bark-Knuckle Boxer"),
    (2, "Melkotian Adjudicator"),
    (1, "Captain Benjamin Sisko"),
    (2, "Fatal Lore"),
    (1, "Library of Lat-Nam"),
    (2, "Fact or Fiction"),
    (2, "Do or Die"),
    (2, "Make an Example"),
    (1, "Lich's Mirror"),
    (2, "Young Wolf"),
    (1, "Ral Zarek"),
    (1, "Emerald Charm"),
];
const LEFTOVERS: &[(usize, &str)] = &[
    (24, "City of Brass"),
    (3, "Garth One-Eye"),
    (1, "Disenchant"),
    (1, "Braingeyser"),
    (2, "Terror"),
    (1, "Shivan Dragon"),
    (1, "Regrowth"),
    (3, "Black Lotus"),
    (3, "Magar of the Magic Strings"),
    (4, "Space Beleren"),
    (2, "Optimus Prime, Hero"),
    (3, "Jade Seedstones"),
    (3, "Saheeli's Lattice"),
    (3, "Tapestry Warden"),
    (2, "Debris Field Crusher"),
    (3, "Strong, the Brutish Thespian"),
];
/// Permissions to play cards, and players who make choices for each other.
const PERMITTING: &[(usize, &str)] = &[
    (12, "City of Brass"),
    (4, "Cryptic Spires (W U)"),
    (4, "Cryptic Spires (B R)"),
    (3, "Evolving Wilds"),
    (3, "Swamp"),
    (4, "Serra Paragon"),
    (3, "Torrential Gearhulk"),
    (2, "Exquisite Archangel"),
    (4, "Cautious Survivor"),
    (4, "Opposition Agent"),
    (4, "Word of Command"),
    (3, "Dark Ritual"),
    (3, "Terror"),
    (3, "Raging Goblin"),
    (2, "Disenchant"),
    // Something that can be cast without any lands left, for Word of Command.
    (6, "Memnite"),
    (2, "Diabolic Tutor"),
];
const STICKERS: &[(usize, &str)] = &[
    (20, "City of Brass"),
    (2, "Ambassador Blorpityblorpboop"),
    (2, "Angelic Harold"),
    (2, "Baaallerina"),
    (2, "_____ Balls of Fire"),
    (2, "Big Winner"),
    (3, "Clandestine Chameleon"),
    (2, "Command Performance"),
    (2, "_____ Goblin"),
    (2, "Lineprancers"),
    (2, "Pin Collection"),
    (2, "Prize Wall"),
    (2, "Roxi, Publicist to the Stars"),
    (2, "Scampire"),
    (3, "Ticketomaton"),
    (2, "Tusk and Whiskers"),
    (2, "Unlawful Entry"),
    (2, "Wicker Picker"),
    (2, "Wolf in _____ Clothing"),
    (2, "Dreamtail Heron"),
    (2, "Clone"),
];
const KEEPING: &[(usize, &str)] = &[
    (14, "City of Brass"),
    (5, "Forest"),
    (4, "Island"),
    (2, "Claustrophobia"),
    (1, "Winter Orb"),
    (1, "Static Orb"),
    (1, "Smoke"),
    (2, "Rubinia Soulsinger"),
    (2, "Ray of Command"),
    (1, "Blatant Thievery"),
    (1, "Living Plane"),
    (2, "Concordant Crossroads"),
    (1, "Duskana, the Rage Mother"),
    (3, "Gliding Licid"),
    (1, "Wall of Tears"),
    (1, "Aspect of Wolf"),
    (2, "Spiteful Hexmage"),
    (2, "Monstrous Rage"),
    (1, "Asinine Antics"),
    (2, "Ellivere of the Wild Court"),
    (2, "Protective Parents"),
    (2, "Lord Skitter's Blessing"),
    (3, "Break Down"),
    (1, "Naturalize"),
    (3, "Runeclaw Bear"),
    (2, "Memnite"),
];
const COPIES: &[(usize, &str)] = &[
    (3, "Forest"),
    (3, "City of Brass"),
    (4, "Island"),
    (4, "Mountain"),
    (3, "Mutavault"),
    (2, "Runeclaw Bear"),
    (2, "Faceless Butcher"),
    (2, "Unstable Shapeshifter"),
    (1, "Dimir Doppelganger"),
    (1, "Cytoshape"),
    (1, "Mirrorweave"),
    (2, "Mirage Mirror"),
    (1, "Chimeric Staff"),
    (1, "Olivia Voldaren"),
    (1, "Rite of Replication"),
    (1, "Heat Shimmer"),
    (1, "Kiki-Jiki, Mirror Breaker"),
    (1, "Second Harvest"),
    (1, "Soul Separator"),
    (1, "Fork"),
    (1, "Emerald Charm"),
    (1, "Double Major"),
    (2, "Isochron Scepter"),
    (1, "Switcheroo"),
    (1, "Zada, Hedron Grinder"),
    (1, "Frontline Heroism"),
    (1, "Aethersnatch"),
];
const LAYERS_WHITE_BLUE: &[(usize, &str)] = &[
    (8, "Plains"),
    (9, "Island"),
    (3, "City of Brass"),
    (1, "Glorious Anthem"),
    (1, "Honor of the Pure"),
    (1, "Moment of Triumph"),
    (1, "Holy Strength"),
    (1, "Humility"),
    (1, "Dress Down"),
    (1, "Archetype of Imagination"),
    (1, "Archetype of Courage"),
    (1, "Levitation"),
    (1, "Rune of Flight"),
    (1, "Flight"),
    (1, "Ovinize"),
    (1, "Turn to Frog"),
    (1, "Frogify"),
    (1, "Opalescence"),
    (1, "March of the Machines"),
    (1, "Ensoul Artifact"),
    (1, "Spreading Seas"),
    (1, "Imprisoned in the Moon"),
    (1, "Aquitect's Will"),
    (1, "Control Magic"),
    (1, "Confiscate"),
    (1, "Threads of Disloyalty"),
    (1, "Master Thief"),
    (1, "Sower of Temptation"),
    (1, "Merfolk Thaumaturgist"),
    (1, "Inside Out"),
    (1, "Conversion"),
    (1, "Mistform Ultimus"),
    (1, "Transguild Courier"),
    (1, "Karn, Silver Golem"),
    (1, "Mutavault"),
    (2, "Serra Angel"),
    (2, "Memnite"),
    (1, "Sol Ring"),
    (1, "Savannah Lions"),
];
const LAYERS_BLACK_RED_GREEN: &[(usize, &str)] = &[
    (6, "Swamp"),
    (6, "Mountain"),
    (7, "Forest"),
    (1, "Dryad Arbor"),
    (1, "Muraganda Petroglyphs"),
    (1, "Unholy Strength"),
    (1, "Giant Growth"),
    (1, "Overrun"),
    (1, "Untamed Might"),
    (1, "Sorceress Queen"),
    (1, "Maro"),
    (1, "Nightmare"),
    (1, "Tarmogoyf"),
    (1, "Gaea's Avenger"),
    (1, "Ghostfire"),
    (1, "Yixlid Jailer"),
    (1, "Lignify"),
    (1, "Blood Moon"),
    (1, "Urborg, Tomb of Yawgmoth"),
    (1, "Song of the Dryads"),
    (1, "Living Lands"),
    (1, "Kormus Bell"),
    (1, "Dralnu's Crusade"),
    (1, "Svogthos, the Restless Tomb"),
    (1, "Crimson Wisps"),
    (1, "Act of Treason"),
    (1, "Mutavault"),
    (1, "Karn, Silver Golem"),
    (1, "Transguild Courier"),
    (2, "Raging Goblin"),
    (2, "Memnite"),
    (1, "Sol Ring"),
    (2, "Gray Ogre"),
];

const PREVENTING: &[(usize, &str)] = &[
    (12, "Plains"),
    (6, "Mountain"),
    (4, "City of Brass"),
    (1, "Mending Hands"),
    (1, "Healing Salve"),
    (2, "Samite Healer"),
    (1, "Wojek Apothecary"),
    (1, "Test of Faith"),
    (1, "Awe Strike"),
    (2, "Shadowbane"),
    (2, "Circle of Protection: Red"),
    (1, "Urza's Armor"),
    (1, "Daunting Defender"),
    (2, "Battletide Alchemist"),
    (1, "Swans of Bryn Argoll"),
    (1, "Stormwild Capridor"),
    (1, "Selfless Squire"),
    (1, "Skullcrack"),
    (1, "Furnace of Rath"),
    (1, "Gratuitous Violence"),
    (1, "Fire Servant"),
    (2, "Pariah"),
    (2, "Palisade Giant"),
    (1, "Jade Monolith"),
    (2, "Harm's Way"),
    (1, "Worship"),
    (1, "Debt of Loyalty"),
    (1, "Wrath of God"),
    (1, "Protection Magic"),
    (1, "Incinerate"),
    (2, "Pyroclasm"),
    (2, "Lightning Bolt"),
];
const REPLACING: &[(usize, &str)] = &[
    (12, "City of Brass"),
    (6, "Forest"),
    (4, "Swamp"),
    (1, "Fog"),
    (1, "Phytohydra"),
    (1, "Boon Reflection"),
    (1, "Tainted Remedy"),
    (1, "Thought Reflection"),
    (1, "Obstinate Familiar"),
    (2, "Notion Thief"),
    (1, "Words of Worship"),
    (1, "Words of Wilding"),
    (3, "Drudge Skeletons"),
    (1, "Welding Jar"),
    (1, "Rest in Peace"),
    (1, "Leyline of the Void"),
    (2, "Gravebane Zombie"),
    (2, "Nissa's Chosen"),
    (1, "Legacy Weapon"),
    (1, "Magma Spray"),
    (1, "Anger of the Gods"),
    (2, "Doubling Season"),
    (2, "Hardened Scales"),
    (1, "Cryogenic Stasis"),
    (2, "Raise the Alarm"),
    (1, "Divination"),
    (1, "Ajani's Pridemate"),
    (1, "Angel's Mercy"),
    (1, "Murder"),
    (2, "Memnite"),
];

/// How things enter. The mana is nearly free so that they do.
const ENTERING: &[(usize, &str)] = &[
    (14, "City of Brass"),
    (4, "Watery Grave"),
    (3, "Uncharted Haven"),
    (2, "Dryad Arbor"),
    (2, "Gilded Lotus"),
    (2, "Scarwood Treefolk"),
    (1, "Orb of Dreams"),
    (1, "Kismet"),
    (1, "Ivy Elemental"),
    (1, "Necrogen Censer"),
    (1, "Hooded Hydra"),
    (3, "Clone"),
    (2, "Vesuvan Doppelganger"),
    (2, "Sculpting Steel"),
    (1, "Altered Ego"),
    (2, "Wall of Stolen Identity"),
    (1, "Essence of the Wild"),
    (2, "Metamorphic Alteration"),
    (1, "Quirion Elves"),
    (1, "Hall of Triumph"),
    (1, "Adaptive Automaton"),
    (1, "Phyrexian Processor"),
    (1, "Sutured Ghoul"),
    (1, "Palace Siege"),
    (1, "Primal Clay"),
    (1, "Aquamorph Entity"),
    (1, "Gather Specimens"),
    (1, "Doubling Season"),
    (1, "Chandra Nalaar"),
    (2, "Zombify"),
    (2, "Wall of Omens"),
    (1, "Void Maw"),
];
const ENTERING_NOT: &[(usize, &str)] = &[
    (14, "City of Brass"),
    (4, "Watery Grave"),
    (2, "Dryad Arbor"),
    (2, "Containment Priest"),
    (2, "Grafdigger's Cage"),
    (2, "Solemnity"),
    (1, "Melira's Keepers"),
    (1, "Shifting Sky"),
    (1, "Engineered Plague"),
    (1, "Cursed Rack"),
    (2, "Galvanic Blast"),
    (2, "Gather Specimens"),
    (3, "Clone"),
    (2, "Zombify"),
    (2, "Raise the Alarm"),
    (2, "Ivy Elemental"),
    (2, "Necrogen Censer"),
    (1, "Chandra Nalaar"),
    (2, "Replenish"),
    (1, "Shifting Sky"),
    (2, "Primal Clay"),
];

const SKIPPING: &[(usize, &str)] = &[
    (10, "Island"),
    (10, "Plains"),
    (2, "Fatigue"),
    (2, "Stasis"),
    (2, "Eon Hub"),
    (3, "Meditate"),
    (2, "Chronatog"),
    (2, "Moment of Silence"),
    (2, "False Peace"),
    (2, "Stonehorn Dignitary"),
    (2, "Savor the Moment"),
    (2, "Time Vault"),
    (2, "Yosei, the Morning Star"),
    (1, "Time Walk"),
    (3, "Boros Swiftblade"),
    (4, "Memnite"),
    (4, "Savannah Lions"),
];

const MAKING: &[(usize, &str)] = &[
    (5, "Forest"),
    (5, "Mountain"),
    (5, "Plains"),
    (3, "Cavern of Souls"),
    (2, "Boseiju, Who Shelters All"),
    (2, "Hall of the Bandit Lord"),
    (2, "Mana Reflection"),
    (2, "Nyxbloom Ancient"),
    (2, "Pulse of Llanowar"),
    (4, "Generator Servant"),
    (3, "Kira Nerys, Firebrand"),
    (2, "Alms Collector"),
    (1, "Divine Intervention"),
    (2, "Lightning Bolt"),
    (4, "Goblin Piker"),
    (4, "Raise the Alarm"),
    (2, "Doubling Cube"),
];
const TAKING: &[(usize, &str)] = &[
    (10, "Swamp"),
    (10, "Island"),
    (2, "Dissipate"),
    (2, "Unbreathing Horde"),
    (2, "Memory Lapse"),
    (2, "Remand"),
    (3, "Contamination"),
    (2, "Deep Water"),
    (4, "Sindbad"),
    (2, "Thought Reflection"),
    (3, "Divination"),
    (3, "Night's Whisper"),
    (2, "Sol Ring"),
    (3, "Counterspell"),
    (4, "Memnite"),
    (4, "Narcomoeba"),
];

/// Keyword actions made of other instructions.
const ACTIONS_BLUE_GREEN: &[(usize, &str)] = &[
    (12, "Forest"),
    (12, "Island"),
    (2, "Opt"),
    (1, "Crystal Ball"),
    (2, "Spin into Myth"),
    (3, "Merfolk Branchwalker"),
    (3, "Jadelight Ranger"),
    (3, "Wildgrowth Walker"),
    (2, "Topography Tracker"),
    (2, "Dusyut Earthcarver"),
    (3, "Aeromunculus"),
    (3, "Hypnotic Grifter"),
    (2, "Cached Defenses"),
    (3, "Steady Progress"),
    (2, "Contagion Clasp"),
    (3, "Manifest Dread"),
    (2, "Paranormal Analyst"),
    (2, "Sylvan Echoes"),
    (2, "Enhanced Surveillance"),
    (1, "Kenessos, Priest of Thassa"),
];
const ACTIONS_THE_REST: &[(usize, &str)] = &[
    (6, "Mountain"),
    (6, "Swamp"),
    (6, "Island"),
    (6, "Plains"),
    (3, "Forest"),
    (3, "Flamespeaker Adept"),
    (3, "Notion Rain"),
    (3, "Dimir Spybug"),
    (4, "Lash Out"),
    (3, "Krumar Initiate"),
    (2, "Iron Monger, Sadistic Tycoon"),
    (3, "Hypnotic Grifter"),
    (3, "Dromoka Captain"),
    (3, "Wayfaring Temple"),
    (3, "Raise the Alarm"),
    (3, "Patient Instructor"),
    (3, "Unassuming Sage"),
    (1, "Niko, Light of Hope"),
    (3, "Opt"),
];

/// Keyword actions with code of their own, more of them in each deck than usual.
const DOING_WHITE_BLUE_BLACK: &[(usize, &str)] = &[
    (8, "Plains"),
    (8, "Island"),
    (10, "Swamp"),
    (2, "Beacon of Immortality"),
    (3, "Jeering Homunculus"),
    (2, "Bruvac the Grandiloquent"),
    (3, "Mindshrieker"),
    (3, "Aven Mindcensor"),
    (3, "Osseous Exhale"),
    (2, "Flameblast Dragon"),
    (3, "Hymn to Tourach"),
    (3, "Coercion"),
    (3, "Lobotomy"),
    (2, "Divine Visitation"),
    (3, "Raise the Alarm"),
    (2, "Morality Shift"),
    (3, "Tree of Perdition"),
    (2, "Grafted Wargear"),
];
const DOING_RED_GREEN: &[(usize, &str)] = &[
    (8, "Forest"),
    (6, "Mountain"),
    (4, "Island"),
    (3, "Swamp"),
    (4, "Krosan Verge"),
    (2, "Plains"),
    (3, "Unleash Fury"),
    (3, "Choose Your Weapon"),
    (3, "Vorel of the Hull Clade"),
    (3, "Hardened Scales"),
    (4, "Prey Upon"),
    (3, "Foe-Razer Regent"),
    (4, "Bothersome Quasit"),
    (4, "Seed of Hope"),
    (2, "Harness Infinity"),
    (3, "Grafted Wargear"),
    (4, "Merfolk Branchwalker"),
    (3, "Craw Wurm"),
];

fn games(n: u64) -> u64 {
    if std::env::var("MTG_QUICK").is_ok() { n / 10 } else { n }
}

/// Random games, and a few with players who know what they want. Those take many times as long.
fn check_many(
    m: &Matchup,
    series: u64,
    games: u64,
    every: usize,
    threads: Option<usize>,
) -> Result<Vec<Outcome>, String> {
    let out = check::check_many(m, series, games, every, threads)?;
    let agents = vec![AgentKind::Heuristic; m.decks.len()];
    // On crowded boards they think for long.
    let config = Config { decision_limit: 1500, ..m.config.clone() };
    let m = Matchup { agents, config, ..m.clone() };
    check::check_many(&m, series, games.div_ceil(60), 100, threads)?;
    Ok(out)
}

fn matchup(a: &[(usize, &str)], b: &[(usize, &str)]) -> Matchup {
    table(&[a, b])
}
/// One player with each of these decks.
fn table(decks: &[&[(usize, &str)]]) -> Matchup {
    let db = CardDb::fixtures();
    // City of Brass, tapped at random, kills its player before anything expensive is cast.
    let hurts =
        |d: &[(usize, &str)]| d.iter().any(|(n, card)| *n >= 12 && *card == "City of Brass");
    let starting_life = if decks.iter().any(|d| hurts(d)) { 100 } else { 20 };
    let agents = vec![AgentKind::Random; decks.len()];
    let decks = decks.iter().map(|d| db.deck(d).unwrap().into()).collect();
    Matchup {
        config: Config { starting_life: Some(starting_life), ..Config::default() },
        alternate_first: false,
        ..Matchup::new(decks, agents, CardDb::reference())
    }
}

#[test]
fn random_games_keep_every_promise() {
    let out = check_many(&matchup(BEARS, ALL), 1, games(300), 15, None).unwrap();
    // Sanity: games really are played, and end in the ways expected.
    assert!(out.iter().all(|o| !matches!(o.result, GameResult::Aborted(_))));
    for p in [0, 1] {
        assert!(out.iter().any(|o| o.result == GameResult::Win(PlayerId(p))));
        assert!(out.iter().any(|o| o.first == PlayerId(p)));
    }
    assert!(out.iter().any(|o| o.lost.contains(&Some(LossReason::Life))));
}

#[test]
fn games_with_spells_and_abilities_keep_every_promise() {
    let out = check_many(&matchup(BLUE_RED, WHITE_BLACK_GREEN), 5, games(300), 15, None).unwrap();
    assert!(out.iter().all(|o| !matches!(o.result, GameResult::Aborted(_))));
    // With the same strange deck on both sides, more spells find a match.
    check_many(&matchup(BLUE_RED, BLUE_RED), 6, games(100), 15, None).unwrap();
}

#[test]
fn games_with_counters_and_tokens_keep_every_promise() {
    check_many(&matchup(COUNTERS, COUNTERS), 7, games(100), 15, None).unwrap();
    check_many(&matchup(COUNTERS, WHITE_BLACK_GREEN), 8, games(60), 15, None).unwrap();
}

#[test]
fn games_with_unusual_mana_keep_every_promise() {
    check_many(&matchup(MANA, MANA), 9, games(30), 15, None).unwrap();
    check_many(&matchup(MANA, COUNTERS), 10, games(30), 15, None).unwrap();
}

#[test]
fn games_with_keyword_actions_keep_every_promise() {
    let decks = [ACTIONS_BLUE_GREEN, ACTIONS_THE_REST];
    check_many(&matchup(decks[0], decks[0]), 36, games(60), 15, None).unwrap();
    check_many(&matchup(decks[1], decks[1]), 37, games(60), 15, None).unwrap();
    check_many(&matchup(decks[0], decks[1]), 38, games(60), 15, None).unwrap();
}

#[test]
fn games_with_basic_actions_keep_every_promise() {
    let decks = [DOING_WHITE_BLUE_BLACK, DOING_RED_GREEN];
    check_many(&matchup(decks[0], decks[0]), 39, games(60), 15, None).unwrap();
    check_many(&matchup(decks[1], decks[1]), 40, games(60), 15, None).unwrap();
    check_many(&matchup(decks[0], decks[1]), 41, games(60), 15, None).unwrap();
}

const MARKERS_WHITE_BLUE: &[(usize, &str)] = &[
    (12, "Plains"),
    (8, "Island"),
    (2, "Mountain"),
    (2, "Forest"),
    (4, "Unity of Purpose"),
    (3, "Relentless Advance"),
    (3, "Keeper of the Quiet Hour"),
    (4, "Wild Unraveling"),
    (4, "Absolving Lammasu"),
    (4, "Lyev Skyknight"),
    (4, "Steward of Solidarity"),
    (4, "Watchful Naga"),
    (2, "Hill Giant"),
    (2, "Domesticated Hydra"),
];
const MARKERS_THE_REST: &[(usize, &str)] = &[
    (8, "Swamp"),
    (8, "Mountain"),
    (8, "Forest"),
    (3, "Saddleback Lagac"),
    (3, "Hydra Broodmaster"),
    (3, "Domesticated Hydra"),
    (4, "Easterling Vanguard"),
    (3, "Widespread Brutality"),
    (4, "Sinister Gnarlbark"),
    (4, "Convenient Target"),
    (4, "Repeat Offender"),
    (3, "Watchful Naga"),
    (3, "Trueheart Twins"),
    (2, "Shock"),
];

// [CR 701.35, 701.37, 701.41, 701.43, 701.47, 701.60, 701.68, 701.71]
#[test]
fn games_with_markers_keep_every_promise() {
    let decks = [MARKERS_WHITE_BLUE, MARKERS_THE_REST];
    check_many(&matchup(decks[0], decks[0]), 42, games(60), 15, None).unwrap();
    check_many(&matchup(decks[1], decks[1]), 43, games(60), 15, None).unwrap();
    check_many(&matchup(decks[0], decks[1]), 44, games(60), 15, None).unwrap();
}

const NEWER_BLACK_RED_GREEN: &[(usize, &str)] = &[
    (9, "Forest"),
    (8, "Mountain"),
    (4, "Swamp"),
    (4, "Hidden Nursery"),
    (4, "Etali's Favor"),
    (3, "Curator of Sun's Creation"),
    (3, "Vitu-Ghazi Inspector"),
    (3, "Corpseberry Cultivator"),
    (3, "Earthbending Lesson"),
    (4, "Earth Village Ruffians"),
    (3, "Feed the Cycle"),
    (2, "Rohirrim Chargers"),
    (2, "Grafted Wargear"),
    (2, "Plains"),
    (3, "Shock"),
    (3, "Hill Giant"),
];
const NEWER_WHITE_BLUE_BLACK: &[(usize, &str)] = &[
    (9, "Island"),
    (7, "Swamp"),
    (6, "Plains"),
    (2, "Mountain"),
    (3, "Forensic Researcher"),
    (3, "Surveillance Monitor"),
    (3, "Plea for Power"),
    (3, "Council's Judgment"),
    (3, "Capital Punishment"),
    (3, "Brago's Representative"),
    (3, "The Valeyard"),
    (3, "Great Intelligence's Plan"),
    (3, "Whirlwind Technique"),
    (3, "Dr. McCoy, Surly Surgeon"),
    (3, "Borg Queen, Perfection Manifest"),
    (3, "Memnite"),
];

// [CR 701.38, 701.55, 701.57, 701.59, 701.61, 701.65, 701.66, 701.69, 701.72]
#[test]
fn games_with_newer_actions_keep_every_promise() {
    let decks = [NEWER_BLACK_RED_GREEN, NEWER_WHITE_BLUE_BLACK];
    check_many(&matchup(decks[0], decks[0]), 45, games(60), 15, None).unwrap();
    check_many(&matchup(decks[1], decks[1]), 46, games(60), 15, None).unwrap();
    check_many(&matchup(decks[0], decks[1]), 47, games(60), 15, None).unwrap();
}

const WISHES: &[(usize, &str)] = &[
    (8, "Swamp"),
    (8, "Mountain"),
    (4, "Island"),
    (4, "Forest"),
    (4, "Pop Quiz"),
    (4, "Retriever Phoenix"),
    (2, "Introduction to Prophecy"),
    (3, "Inkling Summoning"),
    (4, "Living Wish"),
    (4, "Death Wish"),
    (3, "Hill Giant"),
    (3, "Shock"),
];
const WISHES_SIDEBOARD: &[(usize, &str)] = &[
    (2, "Introduction to Prophecy"),
    (2, "Inkling Summoning"),
    (2, "Earthbending Lesson"),
    (2, "Memnite"),
    (2, "Craw Wurm"),
    (2, "Hidden Nursery"),
    (2, "Shock"),
];

// Games in which cards come from outside. [CR 400.11b, 701.48]
#[test]
fn games_with_sideboards_keep_every_promise() {
    let mut m = matchup(WISHES, WISHES);
    for deck in &mut m.decks {
        deck.sideboard = CardDb::fixtures().deck(WISHES_SIDEBOARD).unwrap();
    }
    check_many(&m, 48, games(100), 12, None).unwrap();
}

const WATERBENDING: &[(usize, &str)] = &[
    (12, "Island"),
    (8, "Swamp"),
    (4, "Flexible Waterbender"),
    (4, "Ruthless Waterbender"),
    (4, "North Pole Patrol"),
    (4, "Spirit Water Revival"),
    (4, "Memnite"),
    (4, "Sol Ring"),
];
// Things are tapped instead of paying mana. [CR 701.67]
#[test]
fn games_with_waterbending_keep_every_promise() {
    check_many(&matchup(WATERBENDING, WATERBENDING), 49, games(100), 12, None).unwrap();
}

const KEYWORDS_WHITE_RED: &[(usize, &str)] = &[
    (9, "Plains"),
    (9, "Mountain"),
    (2, "Ash Barrens"),
    (2, "Bonesplitter"),
    (2, "Luxior, Giada's Gift"),
    (3, "Puresteel Paladin"),
    (3, "Auriok Steelshaper"),
    (2, "Decree of Justice"),
    (3, "Drannith Stinger"),
    (2, "Fluctuator"),
    (3, "Eternal Dragon"),
    (3, "Benalish Cavalry"),
    (3, "Cavalry Master"),
    (3, "Avalanche Riders"),
    (3, "Homing Sliver"),
    (2, "Chandra Nalaar"),
];
const KEYWORDS_BLUE_BLACK_GREEN: &[(usize, &str)] = &[
    (8, "Forest"),
    (6, "Swamp"),
    (6, "Island"),
    (3, "Blackblade Reforged"),
    (4, "Street Wraith"),
    (4, "Krosan Tusker"),
    (3, "Faith of the Devoted"),
    (1, "Stabilizer"),
    (4, "Waterfall Aerialist"),
    (4, "Pouncing Jaguar"),
    (4, "Typhoid Rats"),
    (3, "Homing Sliver"),
];
// Keyword abilities that stand for others. [CR 702.1]
#[test]
fn games_with_keyword_costs_keep_every_promise() {
    let m = matchup(KEYWORDS_WHITE_RED, KEYWORDS_BLUE_BLACK_GREEN);
    check_many(&m, 50, games(100), 12, None).unwrap();
}

const PROTECTING_WHITE_GREEN: &[(usize, &str)] = &[
    (9, "Plains"),
    (7, "Forest"),
    (2, "Detection Tower"),
    (3, "Slippery Bogle"),
    (3, "Knight of Grace"),
    (1, "Leyline of Sanctity"),
    (1, "Ivory Mask"),
    (2, "Lightning Greaves"),
    (3, "White Knight"),
    (3, "Mother of Runes"),
    (3, "Voice of All"),
    (2, "Flickering Ward"),
    (2, "Spectra Ward"),
    (2, "Benevolent Blessing"),
    (2, "Concerted Effort"),
    (2, "The One Ring"),
    (3, "Glistener Elf"),
    (3, "Venerated Rotpriest"),
    (3, "Giant Growth"),
    (2, "Ajani's Pridemate"),
];
const PROTECTING_BLUE_BLACK_RED: &[(usize, &str)] = &[
    (8, "Swamp"),
    (6, "Island"),
    (6, "Mountain"),
    (2, "Glaring Spotlight"),
    (3, "Darksteel Myr"),
    (3, "True-Name Nemesis"),
    (1, "Progenitus"),
    (4, "Vampire Nighthawk"),
    (3, "Basilisk Collar"),
    (3, "Boggart Ram-Gang"),
    (2, "Everlasting Torment"),
    (4, "Bilious Skulldweller"),
    (4, "Murder"),
    (4, "Lightning Bolt"),
    (3, "Prodigal Sorcerer"),
    (2, "Clone"),
    (2, "Pyroclasm"),
];
// What can't be done to something, and what damage does. [CR 702.11, 702.12, 702.15, 702.16]
#[test]
fn protected_games_keep_every_promise() {
    let m = matchup(PROTECTING_WHITE_GREEN, PROTECTING_BLUE_BLACK_RED);
    check_many(&m, 51, games(100), 12, None).unwrap();
}

const PHASING_BLUE: &[(usize, &str)] = &[
    (18, "Island"),
    (2, "Teferi's Isle"),
    (4, "Breezekeeper"),
    (3, "Reality Ripple"),
    (3, "Vanishing"),
    (3, "Slip Out the Back"),
    (2, "Taniwha"),
    (4, "Ertai's Familiar"),
    (4, "Shimmering Efreet"),
    (3, "Time and Tide"),
    (3, "Cloak of Invisibility"),
    (3, "Shimmer"),
    (4, "Bonesplitter"),
    (4, "Memnite"),
];
const PHASING_WHITE_BLACK: &[(usize, &str)] = &[
    (12, "Plains"),
    (12, "Swamp"),
    (4, "Oubliette"),
    (4, "Teferi's Protection"),
    (4, "Bonesplitter"),
    (4, "White Knight"),
    (4, "Vampire Nighthawk"),
    (4, "Basilisk Collar"),
    (4, "Concerted Effort"),
    (4, "Gray Ogre"),
    (4, "Memnite"),
];
// What is phased out isn't lost. [CR 702.26]
#[test]
fn phasing_games_keep_every_promise() {
    let m = matchup(PHASING_BLUE, PHASING_WHITE_BLACK);
    check_many(&m, 52, games(100), 12, None).unwrap();
}

const BANDING_WHITE: &[(usize, &str)] = &[
    (18, "Plains"),
    (3, "Cathedral of Serra"),
    (2, "Desert"),
    (6, "Benalish Hero"),
    (6, "Mesa Pegasus"),
    (5, "Shield Bearer"),
    (6, "Camel"),
    (4, "Baton of Morale"),
    (4, "Memnite"),
    (3, "White Knight"),
    (3, "True-Name Nemesis"),
];
const BANDING_GREEN: &[(usize, &str)] = &[
    (18, "Forest"),
    (2, "Tolaria"),
    (4, "Desert"),
    (5, "Shelkin Brownie"),
    (6, "Master of the Hunt"),
    (4, "Baton of Morale"),
    (5, "Craw Wurm"),
    (5, "Memnite"),
    (4, "Slippery Bogle"),
];
// Forming bands, and dividing damage for the other player. [CR 702.22]
#[test]
fn banding_games_keep_every_promise() {
    let m = matchup(BANDING_WHITE, BANDING_GREEN);
    check_many(&m, 53, games(100), 12, None).unwrap();
}

const FIGHTING_WHITE_BLUE_BLACK: &[(usize, &str)] = &[
    (9, "Plains"),
    (7, "Island"),
    (7, "Swamp"),
    (2, "Devoted Retainer"),
    (3, "Aven Squire"),
    (3, "Wings of the Guard"),
    (2, "Marchesa's Emissary"),
    (2, "Khenra Eternal"),
    (3, "Falcon Abomination"),
    (3, "Gryff Rider"),
    (2, "Topan Freeblade"),
    (3, "Culling Drone"),
    (2, "Hundred-Talon Kami"),
    (3, "Imperious Oligarch"),
    (2, "Ainok Bond-Kin"),
    (2, "Weaponcraft Enthusiast"),
    (3, "Syndic of Tithes"),
    (2, "Silumgar Butcher"),
];
const FIGHTING_RED_GREEN: &[(usize, &str)] = &[
    (7, "Mountain"),
    (8, "Forest"),
    (3, "Plains"),
    (3, "Swamp"),
    (2, "Island"),
    (3, "Wolverine Pack"),
    (3, "Goblin Grappler"),
    (2, "Fumiko the Lowblood"),
    (2, "Frenzy Sliver"),
    (2, "Ulamog's Crusher"),
    (3, "Goblin Wardriver"),
    (3, "Monastery Swiftspear"),
    (2, "Hammer Dropper"),
    (3, "Aegis of the Legion"),
    (3, "Virulent Sliver"),
    (3, "Valeron Wardens"),
    (3, "Safehold Elite"),
    (3, "Strangleroot Geist"),
    (2, "Cloudfin Raptor"),
    (3, "Renegade Krasis"),
];
// Keywords about combat, dying, and growing. [CR 702.23, 702.45, 702.79, 702.100]
#[test]
fn fighting_games_keep_every_promise() {
    let m = matchup(FIGHTING_WHITE_BLUE_BLACK, FIGHTING_RED_GREEN);
    check_many(&m, 54, games(100), 12, None).unwrap();
}

const ARRIVING_ARTIFACTS_BLUE_WHITE: &[(usize, &str)] = &[
    (10, "Island"),
    (6, "Plains"),
    (4, "Mountain"),
    (4, "Forest"),
    (4, "Arcbound Worker"),
    (1, "Arcbound Overseer"),
    (3, "Arcbound Wanderer"),
    (3, "Etched Oracle"),
    (4, "Pentad Prism"),
    (3, "Tidewalker"),
    (3, "Mystic Remora"),
    (2, "Psychic Vortex"),
    (3, "Phyrexian Soulgorger"),
    (4, "Jötun Owl Keeper"),
    (3, "Mistbind Clique"),
    (3, "Clone"),
];
const ARRIVING_GREEN_RED_BLACK: &[(usize, &str)] = &[
    (12, "Forest"),
    (8, "Mountain"),
    (4, "Swamp"),
    (2, "Blastoderm"),
    (1, "Skyshroud Behemoth"),
    (2, "Waning Wurm"),
    (3, "Scab-Clan Mauler"),
    (2, "Petrified Wood-Kin"),
    (3, "Tyrant Guard"),
    (4, "Simic Initiate"),
    (2, "Cytoplast Root-Kin"),
    (2, "Kilnmouth Dragon"),
    (2, "Thunder-Thrash Elder"),
    (2, "Skullmulcher"),
    (2, "Feasting Hobbit"),
    (2, "Fanatic of Xenagos"),
    (3, "Rakdos Cackler"),
    (3, "Zhur-Taa Goblin"),
    (2, "Braid of Fire"),
    (2, "Changeling Berserker"),
];
// Keywords about entering, counters, and staying. [CR 702.24, 702.32, 702.43, 702.72, 702.82]
#[test]
fn arriving_games_keep_every_promise() {
    let m = matchup(ARRIVING_ARTIFACTS_BLUE_WHITE, ARRIVING_GREEN_RED_BLACK);
    check_many(&m, 55, games(100), 12, None).unwrap();
}

const CASTING_BLUE_RED: &[(usize, &str)] = &[
    (11, "Island"),
    (12, "Mountain"),
    (2, "Whispers of the Muse"),
    (2, "Shattering Pulse"),
    (3, "Burst Lightning"),
    (3, "Jilt"),
    (3, "Everflowing Chalice"),
    (3, "Comet Storm"),
    (3, "Think Twice"),
    (2, "Past in Flames"),
    (3, "Snapcaster Mage"),
    (3, "Radical Idea"),
    (3, "Mulldrifter"),
    (3, "Mardu Scout"),
    (2, "Skewer the Critics"),
    (2, "Comparative Analysis"),
    (3, "Staggershock"),
    (2, "Underworld Breach"),
];
const CASTING_BLACK_GREEN: &[(usize, &str)] = &[
    (12, "Forest"),
    (12, "Swamp"),
    (4, "Gnarlid Pack"),
    (4, "Raven's Crime"),
    (4, "Loathsome Chimera"),
    (4, "Mogis's Favor"),
    (4, "Riveteers Decoy"),
    (4, "Everflowing Chalice"),
];
#[test]
fn casting_games_break_no_rule_of_the_game() {
    let m = matchup(CASTING_BLUE_RED, CASTING_BLACK_GREEN);
    check_many(&m, 56, games(100), 12, None).unwrap();
}

const COPYING_RED_WHITE_BLACK: &[(usize, &str)] = &[
    (12, "Mountain"),
    (6, "Plains"),
    (7, "Swamp"),
    (4, "Grapeshot"),
    (3, "Bitter Ordeal"),
    (3, "Shattering Spree"),
    (3, "Burn Trail"),
    (3, "Light 'Em Up"),
    (3, "Excavation Technique"),
    (4, "Surging Flame"),
    (3, "Sudden Shock"),
    (3, "Venerated Loxodon"),
    (3, "Gurmag Angler"),
    (3, "Candy Grapple"),
];
const CASCADING_ALL_COLORS: &[(usize, &str)] = &[
    (12, "Forest"),
    (6, "Island"),
    (6, "Mountain"),
    (2, "Plains"),
    (2, "Swamp"),
    (4, "Bloodbraid Elf"),
    (1, "The First Sliver"),
    (2, "Averna, the Chaos Bloom"),
    (3, "Krosan Grip"),
    (4, "Frogmite"),
    (3, "Tangle Golem"),
    (1, "Sublime Exhalation"),
    (2, "Heartless Summoning"),
    (4, "Siege Wurm"),
    (3, "Foundry Assembler"),
    (3, "Troublemaker Ouphe"),
    (2, "Ice Out"),
];
#[test]
fn copying_and_cascading_games_break_no_rule_of_the_game() {
    let m = matchup(COPYING_RED_WHITE_BLACK, CASCADING_ALL_COLORS);
    check_many(&m, 57, games(100), 12, None).unwrap();
}

const MODES_RED_WHITE_BLACK: &[(usize, &str)] = &[
    (12, "Mountain"),
    (7, "Plains"),
    (6, "Swamp"),
    (3, "Explosive Derailment"),
    (3, "Requisition Raid"),
    (3, "Thunder Magic"),
    (3, "Vandalblast"),
    (3, "Dynacharge"),
    (3, "Mind Rake"),
    (2, "Borrowed Malevolence"),
    (2, "Roar of the Kha"),
    (2, "Sheer Drop"),
    (3, "Season of the Burrow"),
    (4, "Patron of the Akki"),
    (3, "Hearthfire Hobgoblin"),
    (4, "Goblin Piker"),
    (3, "Anje's Ravager"),
    (3, "Fiery Temper"),
];
const TRICKS_BLUE_BLACK_GREEN: &[(usize, &str)] = &[
    (11, "Island"),
    (10, "Swamp"),
    (4, "Forest"),
    (3, "Dream's Grip"),
    (3, "Cyclonic Rift"),
    (3, "Coastal Discovery"),
    (3, "Wretched Gryff"),
    (2, "It of the Horrid Swarm"),
    (3, "Latchkey Faerie"),
    (3, "Morsel Theft"),
    (3, "Brotherhood Ambushers"),
    (4, "Hired Poisoner"),
    (4, "Prickly Boggart"),
    (3, "Obsessive Search"),
    (4, "Kitchen Imp"),
    (4, "Collective Brutality"),
    (3, "Alpha Myr"),
];
#[test]
fn games_with_modes_and_tricks_break_no_rule_of_the_game() {
    let m = matchup(MODES_RED_WHITE_BLACK, TRICKS_BLUE_BLACK_GREEN);
    check_many(&m, 58, games(100), 12, None).unwrap();
}

const HIDDEN_WHITE_BLUE_BLACK: &[(usize, &str)] = &[
    (12, "Island"),
    (9, "Plains"),
    (4, "Swamp"),
    (3, "Tolaria West"),
    (4, "Ninja of the Deep Hours"),
    (3, "Moonsnare Specialist"),
    (3, "Dimir Infiltrator"),
    (3, "Dizzy Spell"),
    (3, "Skyscribing"),
    (3, "Sky Hussar"),
    (3, "Vizier of Many Faces"),
    (3, "Proven Combatant"),
    (3, "Sunscourge Champion"),
    (4, "Sacred Cat"),
    (4, "Mosquito Guard"),
    (2, "Swell of Courage"),
    (3, "Sun's Bounty"),
    (3, "Unending Whisper"),
    (3, "Spider-Man, Web-Slinger"),
];
const HIDDEN_BLACK_RED_GREEN: &[(usize, &str)] = &[
    (9, "Swamp"),
    (7, "Mountain"),
    (8, "Forest"),
    (3, "Dakmor Salvage"),
    (3, "Oscorp Industries"),
    (3, "Fleshwrither"),
    (3, "Hunting Triad"),
    (3, "Shambling Shell"),
    (3, "Darkblast"),
    (3, "Krovikan Rot"),
    (2, "Garza's Assassin"),
    (4, "Dregscape Zombie"),
    (3, "Vithian Stinger"),
    (4, "Slitherhead"),
    (3, "Drudge Beetle"),
    (3, "Varolz, the Scar-Striped"),
    (3, "Channeled Dragonfire"),
    (3, "Spider-Islanders"),
    (3, "Sadistic Slash"),
    (3, "Spiders-Man, Heroic Horde"),
    (4, "Anje's Ravager"),
];
#[test]
fn games_from_hands_and_graveyards_break_no_rule_of_the_game() {
    let m = matchup(HIDDEN_WHITE_BLUE_BLACK, HIDDEN_BLACK_RED_GREEN);
    check_many(&m, 59, games(100), 12, None).unwrap();
}

const CREWS_WHITE_RED: &[(usize, &str)] = &[
    (13, "Plains"),
    (12, "Mountain"),
    (3, "Hyena Umbra"),
    (3, "Bladehold War-Whip"),
    (3, "Dragoon's Lance"),
    (4, "Rabbit Battery"),
    (3, "Bomat Bazaar Barge"),
    (3, "Mighty Servant of Leuk-o"),
    (4, "Veteran Motorist"),
    (3, "Revoke Privileges"),
    (3, "Quilled Charger"),
    (3, "Dragonback Lancer"),
    (3, "Ultramarines Honour Guard"),
    (4, "Flowerfoot Swordmaster"),
    (3, "Lymph Sliver"),
];
const EXHAUSTS_GREEN_BLUE_RED: &[(usize, &str)] = &[
    (11, "Mountain"),
    (10, "Forest"),
    (4, "Island"),
    (3, "Darksteel Garrison"),
    (3, "Flayer Husk"),
    (3, "Brass Squire"),
    (3, "Getaway Car"),
    (4, "Giant Beaver"),
    (3, "Overlord of the Boilerbilges"),
    (4, "Dragonkin Berserker"),
    (3, "Frenzied Raider"),
    (4, "Draconautics Engineer"),
    (3, "Loot, the Pathfinder"),
    (4, "Elvish Refueler"),
];
#[test]
fn games_with_crews_and_exhaustion_break_no_rule_of_the_game() {
    let m = matchup(CREWS_WHITE_RED, EXHAUSTS_GREEN_BLUE_RED);
    check_many(&m, 60, games(100), 12, None).unwrap();
}

const LATER_BLUE_RED: &[(usize, &str)] = &[
    (12, "Island"),
    (11, "Mountain"),
    (4, "Rift Bolt"),
    (4, "Ancestral Vision"),
    (3, "Riftwing Cloudskate"),
    (3, "Jhoira of the Ghitu"),
    (3, "Epochrasite"),
    (4, "Wibbly-wobbly, Timey-wimey"),
    (3, "Augury Raven"),
    (3, "Saw It Coming"),
    (3, "Djinn of Fool's Fall"),
    (4, "Longhorn Sharpshooter"),
    (3, "Fblthp, Lost on the Range"),
];
const LATER_WHITE_BLACK: &[(usize, &str)] = &[
    (9, "Plains"),
    (10, "Swamp"),
    (4, "Island"),
    (4, "Mountain"),
    (4, "Poison the Cup"),
    (4, "Dream Devourer"),
    (3, "Ethereal Valkyrie"),
    (4, "Aven Interrupter"),
    (4, "Knight Luminary"),
    (3, "Plasma Bolt"),
    (4, "Insatiable Skittermaw"),
    (4, "Kaheera, the Orphanguard"),
    (3, "Obosh, the Preypiercer"),
];
#[test]
fn games_with_cards_set_aside_for_later_break_no_rule_of_the_game() {
    let m = matchup(LATER_BLUE_RED, LATER_WHITE_BLACK);
    check_many(&m, 61, games(100), 12, None).unwrap();
}

const NEWEST_WHITE_BLUE_BLACK: &[(usize, &str)] = &[
    (8, "Plains"),
    (9, "Island"),
    (8, "Swamp"),
    (3, "Skymarcher Aspirant"),
    (3, "Secrets of the Golden City"),
    (3, "Ori, Keeper of Songs"),
    (3, "Momentum Breaker"),
    (3, "The Mind Stone"),
    (3, "Donatello's Technique"),
    (3, "Leonardo, Big Brother"),
    (2, "Decorum Dissertation"),
    (3, "Cruel Alliance"),
    (2, "Open Communications"),
    (2, "Energize"),
    (2, "Marooned"),
    (3, "Crumb and Get It"),
    (2, "Perch Protection"),
    (3, "Jolly Gerbils"),
    (2, "Walking Sarcophagus"),
];
const NEWEST_RED_GREEN: &[(usize, &str)] = &[
    (9, "Mountain"),
    (9, "Forest"),
    (4, "Island"),
    (2, "Plains"),
    (1, "Swamp"),
    (3, "Endrider Catalyzer"),
    (3, "Walking Sarcophagus"),
    (3, "Loxodon Surveyor"),
    (3, "Fire Sages"),
    (1, "Mai and Zuko"),
    (2, "Thorin Oakenshield"),
    (2, "Jennika's Technique"),
    (2, "Hungry Graffalon"),
    (2, "Cuboid Colony"),
    (2, "Germination Practicum"),
    (3, "Volcanic Villain"),
    (2, "Marvel Boy, Noh-Varr"),
    (3, "Beast Mode"),
    (3, "Scrapshooter"),
    (2, "Wear Down"),
    (2, "Longstalk Brawl"),
    (2, "Blooming Blast"),
    (1, "Octomancer"),
];
#[test]
fn games_with_the_newest_keywords_keep_all_invariants() {
    let m = matchup(NEWEST_WHITE_BLUE_BLACK, NEWEST_RED_GREEN);
    check_many(&m, 62, games(100), 12, None).unwrap();
}

const BONDS: &[(usize, &str)] = &[
    (5, "Plains"),
    (4, "Island"),
    (5, "Swamp"),
    (6, "Mountain"),
    (4, "Forest"),
    (3, "Lightning Mauler"),
    (3, "Druid's Familiar"),
    (3, "Absolver Thrull"),
    (3, "Cry of Contrition"),
    (3, "Watcher for Tomorrow"),
    (3, "Vanishment"),
    (3, "Entreat the Angels"),
    (4, "Impulsive Pilferer"),
    (3, "Coalition Skyknight"),
    (3, "Guardian of New Benalia"),
    (3, "Windbrisk Heights"),
    (3, "Scorn-Blade Berserker"),
    (3, "Saiba Cryptomancer"),
    (2, "Glorious Anthem"),
];
#[test]
fn games_with_bonds_keep_all_invariants() {
    check_many(&matchup(BONDS, DISGUISES), 64, games(100), 12, None).unwrap();
}

const FACES: &[(usize, &str)] = &[
    (6, "Mountain"),
    (6, "Plains"),
    (4, "Forest"),
    (6, "Island"),
    (4, "Village Messenger"),
    (4, "Village Ironsmith"),
    (4, "Huntmaster of the Fells"),
    (3, "Conduit of Storms"),
    (4, "Loyal Cathar"),
    (3, "Startled Awake"),
    (3, "Archangel Avacyn"),
    (3, "Moonmist"),
    (3, "Immerwolf"),
    (3, "Elite Vanguard"),
    (2, "Clone"),
    (2, "Cytoshape"),
];
#[test]
fn games_with_double_faced_cards_keep_all_invariants() {
    check_many(&matchup(FACES, FACES), 69, games(100), 12, None).unwrap();
}

const INSETS: &[(usize, &str)] = &[
    (6, "Mountain"),
    (6, "Island"),
    (5, "Plains"),
    (4, "Forest"),
    (4, "Fire"),
    (3, "Wear"),
    (3, "Dusk"),
    (4, "Bonecrusher Giant"),
    (3, "Giant Killer"),
    (3, "Blitz Automaton"),
    (4, "Kazandu Mammoth"),
    (4, "Baithook Angler"),
    (3, "Dirgur Island Dragon"),
    (2, "Memnite"),
    (2, "Clone"),
    (2, "Twincast"),
    (2, "Unsummon"),
    (2, "Glorious Anthem"),
    (1, "Cytoshape"),
];
#[test]
fn games_with_cards_that_can_be_cast_as_several_things_keep_all_invariants() {
    check_many(&matchup(INSETS, INSETS), 70, games(100), 12, None).unwrap();
}

const FRAMES: &[(usize, &str)] = &[
    (9, "Plains"),
    (7, "Island"),
    (4, "Swamp"),
    (4, "Mountain"),
    (4, "History of Benalia"),
    (3, "The Eldest Reborn"),
    (4, "Love Song of Night and Day"),
    (4, "Wizard Class"),
    (4, "Student of Warfare"),
    (3, "Case of the Crimson Pulse"),
    (3, "Debris Field Crusher"),
    (3, "Memnite"),
    (3, "Hill Giant"),
    (3, "Elite Vanguard"),
    (2, "Clone"),
];
#[test]
fn games_with_sagas_classes_and_levels_keep_all_invariants() {
    check_many(&matchup(FRAMES, FRAMES), 71, games(100), 12, None).unwrap();
}

const HALVES: &[(usize, &str)] = &[
    (12, "Island"),
    (7, "Swamp"),
    (5, "Plains"),
    (4, "Bottomless Pool"),
    (3, "Ghostly Dancers"),
    (4, "Nezumi Shortfang"),
    (4, "Jushi Apprentice"),
    (4, "Eyes of Gitaxias"),
    (3, "Clone"),
    (4, "Memnite"),
    (3, "Hill Giant"),
];
#[test]
fn games_with_rooms_and_flip_cards_keep_all_invariants() {
    check_many(&matchup(HALVES, HALVES), 72, games(100), 12, None).unwrap();
}

const TURNING: &[(usize, &str)] = &[
    (7, "Forest"),
    (6, "Mountain"),
    (6, "Plains"),
    (5, "Swamp"),
    (4, "Bird Admirer"),
    (3, "The Celestus"),
    (4, "Tithing Blade"),
    (4, "Invasion of Kylem"),
    (4, "Invasion of Zendikar"),
    (4, "Memnite"),
    (4, "Hill Giant"),
    (3, "Runeclaw Bear"),
    (2, "Elite Vanguard"),
];
#[test]
fn games_with_day_and_night_and_sieges_keep_all_invariants() {
    check_many(&matchup(TURNING, TURNING), 73, games(100), 12, None).unwrap();
}

const PREPARING: &[(usize, &str)] = &[
    (5, "Swamp"),
    (5, "Plains"),
    (4, "Mountain"),
    (4, "Skycoach Waypoint"),
    (2, "Island"),
    (2, "Forest"),
    (4, "Adventurous Eater"),
    (3, "Blazing Firesinger"),
    (3, "Abigale, Poet Laureate"),
    (4, "Biblioplex Tomekeeper"),
    (3, "Codie, Ravenous Codex"),
    (3, "Memnite"),
    (3, "Clone"),
    (2, "Reality Ripple"),
];
#[test]
fn games_with_prepare_spells_keep_all_invariants() {
    check_many(&matchup(PREPARING, PREPARING), 74, games(100), 12, None).unwrap();
}

const NAMES: &[(usize, &str)] = &[
    (6, "Swamp"),
    (9, "Plains"),
    (4, "Island"),
    (3, "Pithing Needle"),
    (3, "Phyrexian Revoker"),
    (3, "Spy Kit"),
    (4, "Meddling Mage"),
    (3, "Runed Halo"),
    (4, "Cabal Therapy"),
    (3, "Petra Sphinx"),
    (4, "Memnite"),
    (4, "Hill Giant"),
];
#[test]
fn games_with_chosen_names_keep_all_invariants() {
    check_many(&matchup(NAMES, NAMES), 75, games(60), 20, None).unwrap();
}

const MELDING: &[(usize, &str)] = &[
    (7, "Swamp"),
    (5, "Mountain"),
    (6, "Plains"),
    (4, "Hanweir Battlements"),
    (4, "Hanweir Garrison"),
    (4, "Graf Rats"),
    (4, "Midnight Scavengers"),
    (3, "Gisela, the Broken Blade"),
    (3, "Bruna, the Fading Light"),
    (2, "Pithing Needle"),
    (2, "Banisher Priest"),
    (3, "Day of Judgment"),
];
#[test]
fn games_with_melding_keep_all_invariants() {
    check_many(&matchup(MELDING, MELDING), 76, games(60), 20, None).unwrap();
}

/// The pairs that say more than that they meld.
const MELD_PAIRS: &[(usize, &str)] = &[
    (5, "Swamp"),
    (5, "Mountain"),
    (6, "Plains"),
    (6, "Forest"),
    (3, "Phyrexian Dragon Engine"),
    (3, "Mishra, Claimed by Gix"),
    (3, "The Mightstone and Weakstone"),
    (3, "Urza, Lord Protector"),
    (3, "Argoth, Sanctum of Nature"),
    (3, "Titania, Voice of Gaea"),
    (3, "Fang, Fearless l'Cie"),
    (3, "Vanille, Cheerful l'Cie"),
    (3, "Llanowar Elves"),
];
#[test]
fn games_with_meld_pairs_keep_every_promise() {
    check_many(&matchup(MELD_PAIRS, MELD_PAIRS), 230, games(60), 20, None).unwrap();
}

const MUTATING: &[(usize, &str)] = &[
    (6, "Forest"),
    (7, "Island"),
    (7, "Plains"),
    (4, "Gemrazer"),
    (4, "Dreamtail Heron"),
    (4, "Cubwarden"),
    (4, "Sea-Dasher Octopus"),
    (4, "Exalted Angel"),
    (3, "Clone"),
    (4, "Memnite"),
    (3, "Day of Judgment"),
    (2, "Banisher Priest"),
];
#[test]
fn games_with_mutate_keep_all_invariants() {
    check_many(&matchup(MUTATING, MUTATING), 77, games(60), 20, None).unwrap();
}

const DUNGEONS: &[(usize, &str)] = &[
    (7, "Plains"),
    (6, "Island"),
    (7, "Swamp"),
    (4, "Dungeon Map"),
    (4, "Shortcut Seeker"),
    (4, "Nadaar, Selfless Paladin"),
    (4, "Dungeon Crawler"),
    (4, "Acererak the Archlich"),
    (4, "Thorn of the Black Rose"),
    (4, "Aarakocra Sneak"),
    (4, "White Plume Adventurer"),
    (4, "Memnite"),
    (4, "Cloudshift"),
];
const ENDING_BLUE: &[(usize, &str)] = &[
    (12, "Island"),
    (6, "Plains"),
    (4, "Time Stop"),
    (4, "Discontinuity"),
    (4, "Sundial of the Infinite"),
    (4, "Mandate of Peace"),
    (4, "Mindslaver"),
    (4, "Manalith"),
    (6, "Memnite"),
    (4, "Savannah Lions"),
];
const ENDING_BLACK_RED: &[(usize, &str)] = &[
    (10, "Swamp"),
    (8, "Mountain"),
    (4, "Glorious End"),
    (4, "Worst Fears"),
    (4, "Mindslaver"),
    (4, "Manalith"),
    (4, "Shock"),
    (4, "Hill Giant"),
    (6, "Memnite"),
];
#[test]
fn games_with_ended_turns_and_controlled_players_keep_all_invariants() {
    check_many(&matchup(ENDING_BLUE, ENDING_BLACK_RED), 79, games(100), 15, None).unwrap();
}

const NEW_GAMES: &[(usize, &str)] = &[
    (12, "Plains"),
    (12, "Manalith"),
    (6, "Shahrazad"),
    (8, "Karn Liberated"),
    (6, "Savannah Lions"),
    (6, "Memnite"),
    (4, "Glory Seeker"),
    (6, "Lightning Bolt"),
];
#[test]
fn games_with_subgames_and_restarts_keep_all_invariants() {
    let mut m = matchup(NEW_GAMES, NEW_GAMES);
    check_many(&m, 80, games(60), 25, None).unwrap();
    // Both happen: seen from the numbers of turns that begin.
    m.config.record_log = true;
    let (mut inner, mut restarts) = (0, 0);
    for i in 0..60 {
        let (mut game, _) = m.game(80, i).unwrap();
        let (mut agents, mut last) = (m.game(80, i).unwrap().1, (0, 0));
        while game.run().is_some() {
            let seat = mtg_sim::Seat::deciding(&game).unwrap();
            let answer = agents[seat.player().index()].decide(&seat);
            let seen = game.observe(PlayerId(0));
            let depth = std::iter::successors(seen.main, |m| m.main.clone()).count();
            inner += usize::from(depth > last.0);
            restarts += usize::from(depth == last.0 && seen.turn < last.1);
            last = (depth, seen.turn);
            game.submit(answer).unwrap();
        }
    }
    assert!(inner > 5 && restarts > 0, "{inner} subgames, {restarts} restarts");
}

const TITLES: &[(usize, &str)] = &[
    (5, "Plains"),
    (5, "Swamp"),
    (5, "Mountain"),
    (6, "Forest"),
    (4, "Queen Marchesa"),
    (4, "Thorn of the Black Rose"),
    (4, "White Plume Adventurer"),
    (4, "Glowing One"),
    (3, "Nuclear Fallout"),
    (4, "Memnite"),
    (4, "Runeclaw Bear"),
    (4, "Dungeon Map"),
];
#[test]
fn games_in_dungeons_keep_all_invariants() {
    let mut m = matchup(DUNGEONS, TITLES);
    check_many(&m, 78, games(60), 20, None).unwrap();
    // Every dungeon is entered, and completed too.
    m.config.record_log = true;
    let (mut entered, mut completed) = (BTreeSet::new(), BTreeSet::new());
    for i in 0..60 {
        let (mut game, mut agents) = m.game(78, i).unwrap();
        play(&mut game, &mut agents);
        for e in game.log() {
            let LogEntry::Events(events) = e else { continue };
            for e in events {
                if let Event::EnterDungeon { card, .. } = e {
                    entered.insert(card.name.clone());
                }
            }
        }
        for p in 0..2 {
            completed.extend(game.player(PlayerId(p)).completed.iter().cloned());
        }
    }
    let is_dungeon = |c: &&Arc<CardDef>| c.types.contains(CardType::Dungeon);
    let all: BTreeSet<_> =
        CardDb::fixtures().iter().filter(is_dungeon).map(|c| c.name.clone()).collect();
    assert_eq!((entered, completed), (all.clone(), all));
}

const EXAMPLES_BLUE_BLACK: &[(usize, &str)] = &[
    (8, "Island"),
    (8, "Swamp"),
    (2, "Plains"),
    (4, "Breeding Pool"),
    (3, "Doomed Dissenter"),
    (3, "Mimic Vat"),
    (2, "Paradise Plume"),
    (3, "Stormscape Battlemage"),
    (3, "Silvergill Adept"),
    (3, "Black Sun's Zenith"),
    (2, "Arbiter of the Ideal"),
    (3, "Copy Artifact"),
    (2, "Quicksilver Gargantuan"),
    (2, "Spitting Image"),
    (3, "Memnite"),
    (3, "Sol Ring"),
];
const EXAMPLES_RED_GREEN_WHITE: &[(usize, &str)] = &[
    (7, "Forest"),
    (7, "Mountain"),
    (4, "Plains"),
    (3, "Swamp"),
    (2, "Island"),
    (3, "Jade Mage"),
    (3, "Dwarven Reinforcements"),
    (2, "Minsc, Beloved Ranger"),
    (2, "Anointed Procession"),
    (2, "Lost Order of Jarkeld"),
    (2, "Arc-Slogger"),
    (2, "Sisters of Stone Death"),
    (3, "Thunderscape Familiar"),
    (3, "Recoup"),
    (3, "Rowen"),
    (2, "Moritte of the Frost"),
    (2, "Frontline Heroism"),
    (3, "Giant Growth"),
];
#[test]
fn games_with_cards_from_examples_keep_all_invariants() {
    let decks = matchup(EXAMPLES_BLUE_BLACK, EXAMPLES_RED_GREEN_WHITE);
    check_many(&decks, 70, games(100), 12, None).unwrap();
}

const RING_WHITE_BLUE: &[(usize, &str)] = &[
    (10, "Island"),
    (10, "Plains"),
    (6, "Forest"),
    (6, "Birthday Escape"),
    (4, "Dreadful as the Storm"),
    (4, "Gandalf, Friend of the Shire"),
    (4, "Galadriel of Lothlórien"),
    (4, "Frodo Baggins"),
    (6, "Memnite"),
    (4, "Tifa's Limit Break"),
];
const RING_WHITE_BLACK: &[(usize, &str)] = &[
    (13, "Swamp"),
    (12, "Plains"),
    (4, "Call of the Ring"),
    (4, "Ringwraiths"),
    (4, "Frodo, Sauron's Bane"),
    (4, "Boromir, Warden of the Tower"),
    (8, "Memnite"),
];
// [CR 701.54, 701.54a, 701.54c]
#[test]
fn games_with_the_ring() {
    check_many(&matchup(RING_WHITE_BLUE, RING_WHITE_BLACK), 68, games(100), 12, None).unwrap();
}

const ODDS_RED_GREEN: &[(usize, &str)] = &[
    (10, "Mountain"),
    (8, "Forest"),
    (6, "Plains"),
    (4, "Serum Powder"),
    (3, "Royal Treatment"),
    (3, "Dwalin, Weaponmaster"),
    (3, "Ashling the Pilgrim"),
    (3, "Primal Adversary"),
    (3, "Saproling Burst"),
    (2, "Sigarda's Splendor"),
    (4, "Shaman's Trance"),
    (3, "Vedalken Orrery"),
    (3, "Wild Evocation"),
    (3, "Ashling, the Limitless"),
    (2, "Armor of Thorns"),
];
const ODDS_BLUE_BLACK: &[(usize, &str)] = &[
    (10, "Island"),
    (8, "Swamp"),
    (6, "Mountain"),
    (4, "Shuri's Fabricator"),
    (3, "Grist, the Hunger Tide"),
    (2, "Forest"),
    (4, "Murktide Regent"),
    (4, "Skeletal Scrying"),
    (3, "Tetravus"),
    (6, "Faithless Looting"),
    (5, "Bomat Courier"),
    (5, "Cryptic Cruiser"),
];
// [CR 103.5b, 118.8c, 406.4, 607.1d, 607.2c, 609.4a, 610.5]
#[test]
fn games_with_odds_and_ends() {
    check_many(&matchup(ODDS_RED_GREEN, ODDS_BLUE_BLACK), 67, games(100), 12, None).unwrap();
}

const BESTOWERS: &[(usize, &str)] = &[
    (10, "Forest"),
    (8, "Island"),
    (6, "Mountain"),
    (4, "Boon Satyr"),
    (4, "Leafcrown Dryad"),
    (3, "Hypnotic Siren"),
    (2, "Garruk's Horde"),
    (2, "Melek, Izzet Paragon"),
    (3, "Inscription of Abundance"),
    (4, "Glacial Ray"),
    (4, "Reach Through Mists"),
    (3, "Evermind"),
    (2, "Torrent of Stone"),
    (3, "Everdream"),
    (4, "Charging Binox"),
    (1, "Play of the Game"),
    (2, "Clone"),
];
#[test]
fn games_with_bestowers_keep_all_invariants() {
    check_many(&matchup(BESTOWERS, RARITIES), 66, games(100), 12, None).unwrap();
}

const RARITIES: &[(usize, &str)] = &[
    (10, "Island"),
    (8, "Swamp"),
    (6, "Plains"),
    (4, "Last Thoughts"),
    (4, "Path of Peril"),
    (3, "Dread Fugue"),
    (4, "Jace, the Perfected Mind"),
    (2, "Enduring Ideal"),
    (2, "Neverending Torment"),
    (4, "Arcanum Wings"),
    (2, "Glorious Anthem"),
    (4, "Watcher for Tomorrow"),
    (4, "Saiba Cryptomancer"),
    (3, "Scorn-Blade Berserker"),
];
#[test]
fn games_with_rarities_keep_all_invariants() {
    check_many(&matchup(RARITIES, BONDS), 65, games(100), 12, None).unwrap();
}

const DISGUISES: &[(usize, &str)] = &[
    (9, "Island"),
    (8, "Swamp"),
    (4, "Forest"),
    (3, "Plains"),
    (4, "Nightdrinker Moroii"),
    (4, "Dog Walker"),
    (4, "Bubble Smuggler"),
    (3, "Ransom Note"),
    (3, "Cryptic Coat"),
    (3, "Hide in Plain Sight"),
    (3, "Ethereal Ambush"),
    (3, "Exalted Angel"),
    (3, "Grinning Demon"),
    (3, "Soul Summons"),
    (3, "Shock"),
];
#[test]
fn games_with_disguises_keep_all_invariants() {
    check_many(&matchup(DISGUISES, NEWEST_RED_GREEN), 63, games(100), 12, None).unwrap();
}

/// All decks with cards that have abilities.
const DECKS: &[&[(usize, &str)]] = &[
    SEVERAL_WHITE_BLUE,
    SEVERAL_BLACK,
    WITHIN_RANGE,
    TEAMS,
    HEADS,
    LED_BY_ANYBODY,
    LED_BY_BIRDS,
    LED_BY_VAMPIRES,
    BLUE_RED,
    ACTIONS_BLUE_GREEN,
    ACTIONS_THE_REST,
    VISITING,
    ATTRACTIONS,
    STICKERS,
    TERMS,
    LEFTOVERS,
    PERMITTING,
    DOING_WHITE_BLUE_BLACK,
    DOING_RED_GREEN,
    MARKERS_WHITE_BLUE,
    MARKERS_THE_REST,
    NEWER_BLACK_RED_GREEN,
    NEWER_WHITE_BLUE_BLACK,
    WISHES,
    WATERBENDING,
    PROTECTING_WHITE_GREEN,
    PROTECTING_BLUE_BLACK_RED,
    PHASING_BLUE,
    PHASING_WHITE_BLACK,
    BANDING_WHITE,
    BANDING_GREEN,
    FIGHTING_WHITE_BLUE_BLACK,
    FIGHTING_RED_GREEN,
    ARRIVING_ARTIFACTS_BLUE_WHITE,
    ARRIVING_GREEN_RED_BLACK,
    CASTING_BLUE_RED,
    CASTING_BLACK_GREEN,
    COPYING_RED_WHITE_BLACK,
    CASCADING_ALL_COLORS,
    MODES_RED_WHITE_BLACK,
    TRICKS_BLUE_BLACK_GREEN,
    HIDDEN_WHITE_BLUE_BLACK,
    HIDDEN_BLACK_RED_GREEN,
    CREWS_WHITE_RED,
    EXHAUSTS_GREEN_BLUE_RED,
    LATER_BLUE_RED,
    LATER_WHITE_BLACK,
    NEWEST_WHITE_BLUE_BLACK,
    NEWEST_RED_GREEN,
    DISGUISES,
    BONDS,
    FACES,
    INSETS,
    FRAMES,
    HALVES,
    TURNING,
    PREPARING,
    NAMES,
    MELDING,
    MELD_PAIRS,
    MUTATING,
    DUNGEONS,
    TITLES,
    ENDING_BLUE,
    ENDING_BLACK_RED,
    NEW_GAMES,
    EXAMPLES_BLUE_BLACK,
    EXAMPLES_RED_GREEN_WHITE,
    RARITIES,
    RING_WHITE_BLUE,
    RING_WHITE_BLACK,
    ODDS_RED_GREEN,
    ODDS_BLUE_BLACK,
    BESTOWERS,
    KEYWORDS_WHITE_RED,
    KEYWORDS_BLUE_BLACK_GREEN,
    WHITE_BLACK_GREEN,
    COUNTERS,
    MANA,
    COSTS,
    LIMITS,
    LIBRARIES,
    PERMISSIONS,
    AURAS,
    EXES,
    TRIGGERS,
    EVASION,
    REQUIREMENTS,
    ATTACKS,
    LAYERS_WHITE_BLUE,
    LAYERS_BLACK_RED_GREEN,
    COPIES,
    PREVENTING,
    REPLACING,
    ENTERING,
    ENTERING_NOT,
    SKIPPING,
    MAKING,
    TAKING,
    FOR_A_TIME,
    TEXT,
    FACE_DOWN,
    KEEPING,
    PARTS,
    CHANCE,
];

// Cards that care about how many opponents there are.
const SEVERAL_WHITE_BLUE: &[(usize, &str)] = &[
    (10, "Plains"),
    (10, "Island"),
    (4, "Assault Griffin"),
    (3, "Mind Control"),
    (3, "Genesis Chamber"),
    (3, "Astral Slide"),
    (4, "Broodbirth Viper"),
    (3, "Eternal Dragon"),
    (2, "Reverse the Sands"),
];
const SEVERAL_BLACK: &[(usize, &str)] = &[
    (13, "City of Brass"),
    (7, "Swamp"),
    (4, "Blood Tyrant"),
    (4, "Entropic Specter"),
    (3, "Soulfire Eruption"),
    (4, "Broodbirth Viper"),
    (3, "Mind Control"),
    (3, "Genesis Chamber"),
];
// [CR 800.4]
#[test]
fn games_with_three_players_keep_every_promise() {
    let m = table(&[SEVERAL_WHITE_BLUE, SEVERAL_BLACK, DOING_RED_GREEN]);
    check_many(&m, 90, games(100), 12, None).unwrap();
}
// [CR 800.4]
#[test]
fn games_with_four_players_keep_every_promise() {
    let m = table(&[SEVERAL_BLACK, NEWER_WHITE_BLUE_BLACK, SEVERAL_WHITE_BLUE, TERMS]);
    check_many(&m, 91, games(60), 12, None).unwrap();
}
// Whose effects reach whom matters for these.
const WITHIN_RANGE: &[(usize, &str)] = &[
    (24, "City of Brass"),
    (3, "Lava Axe"),
    (4, "Captain's Maneuver"),
    (3, "Coat of Arms"),
    (4, "Extractor Demon"),
    (3, "Aether Storm"),
    (4, "Memnite"),
    (3, "Pyroclasm"),
    (3, "Cuombajj Witches"),
    (3, "Fact or Fiction"),
];
// [CR 801.2a, 801.2c, 803.1, 507.1]
#[test]
fn games_with_limited_range_keep_every_promise() {
    let several = [
        (Attacks::Several, vec![1], 5),
        (Attacks::One, vec![1, 2, 0], 4),
        (Attacks::Left, vec![1], 4),
        (Attacks::Right, vec![], 3),
    ];
    let decks = [WITHIN_RANGE, SEVERAL_BLACK, SEVERAL_WHITE_BLUE, WITHIN_RANGE, TERMS];
    for (i, (attacks, ranges, players)) in several.into_iter().enumerate() {
        let mut m = table(&decks[..players]);
        m.config = Config { attacks, ranges, ..m.config };
        check_many(&m, 120 + i as u64, games(30), 12, None).unwrap();
    }
}
// Cards that speak of teams, and creatures to give to teammates.
const TEAMS: &[(usize, &str)] = &[
    (24, "City of Brass"),
    (4, "Rushblade Commander"),
    (4, "Aurora Champion"),
    (4, "Combo Attack"),
    (3, "Imperial Mask"),
    (4, "Memnite"),
    (3, "Mutavault"),
    (3, "Mind Control"),
];
// Where the shared life total matters.
const HEADS: &[(usize, &str)] = &[
    (24, "City of Brass"),
    (3, "Transcendence"),
    (4, "Flame Rift"),
    (3, "Lurking Evil"),
    (3, "Repay in Kind"),
    (4, "Goblin Goon"),
    (3, "Beacon of Immortality"),
    (2, "Reverse the Sands"),
    (3, "Mindslaver"),
    (3, "Time Walk"),
    (4, "Rushblade Commander"),
];
// [CR 805.1, 810.1, 810.4, 810.11]
#[test]
fn games_of_two_headed_giants_keep_every_promise() {
    let decks = [HEADS, TEAMS, SEVERAL_WHITE_BLUE, HEADS, SEVERAL_BLACK, WITHIN_RANGE];
    for (i, heads) in [2, 3].into_iter().enumerate() {
        let mut m = table(&decks[..2 * heads]);
        m.config = Config { starting_life: Some(60), ..Config::two_headed_giant(heads) };
        let out = check_many(&m, 150 + i as u64, games(if heads == 2 { 60 } else { 20 }), 12, None);
        assert!(!out.unwrap().iter().any(|o| matches!(o.result, GameResult::Win(_))));
    }
}
// Players of a team can lose one by one if they don't share a life total. [CR 805.1, 805.4]
#[test]
fn games_with_shared_turns_keep_every_promise() {
    let decks = [SEVERAL_BLACK, TEAMS, HEADS, WITHIN_RANGE, SEVERAL_WHITE_BLUE, TERMS];
    for (i, sizes) in [vec![3, 1], vec![2, 2, 2]].into_iter().enumerate() {
        let rules = Config { shared_turns: true, ..Config::team_vs_team(&sizes) };
        let mut m = table(&decks[..rules.teams.len()]);
        m.config = Config { starting_life: Some(40), ..rules };
        check_many(&m, 160 + i as u64, games(20), 12, None).unwrap();
    }
}
// [CR 807.1, 807.4, 807.5]
#[test]
fn grand_melees_keep_every_promise() {
    let decks = [WITHIN_RANGE, SEVERAL_BLACK, SEVERAL_WHITE_BLUE, HEADS];
    for (i, (players, n)) in [(8, 12), (12, 4)].into_iter().enumerate() {
        let lists: Vec<_> = (0..players).map(|p| decks[p % decks.len()]).collect();
        let mut m = table(&lists);
        m.config = Config::grand_melee();
        check_many(&m, 170 + i as u64, games(n), 12, None).unwrap();
    }
}
// [CR 102.3, 104.2c, 808.1, 809.1, 811.1]
#[test]
fn games_between_teams_keep_every_promise() {
    let variants = [
        Config::team_vs_team(&[2, 2]),
        Config::team_vs_team(&[1, 2]),
        Config::emperor(2, 3),
        Config::alternating_teams(2, 2),
        Config { attacks: Attacks::Right, ..Config::alternating_teams(3, 2) },
    ];
    let decks = [TEAMS, SEVERAL_BLACK, WITHIN_RANGE, TEAMS, SEVERAL_WHITE_BLUE, TERMS];
    for (i, rules) in variants.into_iter().enumerate() {
        let mut m = table(&decks[..rules.teams.len()]);
        // Enough for City of Brass, and not so much that six players take forever.
        m.config = Config { starting_life: Some(40), ..rules };
        let out = check_many(&m, 140 + i as u64, games(20), 12, None).unwrap();
        // Nobody wins alone.
        assert!(!out.iter().any(|o| matches!(o.result, GameResult::Win(_))));
    }
}
/// Every deck of the other tests, at tables of five.
// [CR 800.4]
#[test]
fn games_with_five_players_keep_every_promise() {
    // Attractions have a deck of their own.
    let decks: Vec<_> = DECKS.iter().copied().filter(|d| *d != ATTRACTIONS).collect();
    for (i, some) in decks.chunks(5).enumerate() {
        // The first decks play again to fill the last table.
        let m = table(&[some, &decks[..5 - some.len()]].concat());
        check_many(&m, 92 + i as u64, games(6).max(1), 40, None).unwrap();
    }
}

/// So that the tests above really cover every card.
#[test]
fn every_card_with_an_ability_is_played() {
    let db = CardDb::fixtures();
    let decks = DECKS;
    // Without the numbers lit up on an Attraction.
    let is = |n: &str, name: &str| {
        n.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("))
    };
    let others = [VANGUARDS, SCHEMES, CONSPIRACIES, PLANES, ROLLING, WAGERS];
    let played =
        |name: &str| decks.iter().chain(&others).any(|d| d.iter().any(|(_, n)| is(n, name)));
    let missing: Vec<_> = db
        .iter()
        // Dungeons are in no deck; `games_in_dungeons_keep_all_invariants` visits them.
        .filter(|c| !c.types.contains(CardType::Dungeon))
        .filter(|c| !c.abilities.is_empty() && !played(&c.name))
        .map(|c| c.name.to_string())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn games_with_rules_for_a_time_keep_every_promise() {
    check_many(&matchup(FOR_A_TIME, FOR_A_TIME), 28, games(60), 15, None).unwrap();
}

#[test]
fn games_with_things_that_enter_specially_keep_every_promise() {
    check_many(&matchup(ENTERING, ENTERING), 32, games(100), 15, None).unwrap();
    check_many(&matchup(ENTERING, ENTERING_NOT), 33, games(60), 15, None).unwrap();
}

#[test]
fn games_with_skipped_turns_keep_every_promise() {
    check_many(&matchup(SKIPPING, SKIPPING), 34, games(60), 15, None).unwrap();
}

#[test]
fn games_with_replaced_mana_and_draws_keep_every_promise() {
    check_many(&matchup(MAKING, TAKING), 35, games(60), 15, None).unwrap();
}

#[test]
fn games_with_changing_texts_keep_every_promise() {
    check_many(&matchup(TEXT, TEXT), 29, games(60), 15, None).unwrap();
}

#[test]
fn games_with_face_down_cards_keep_every_promise() {
    let mut m = matchup(FACE_DOWN, FACE_DOWN);
    check_many(&m, 30, games(60), 15, None).unwrap();
    // They do come up.
    m.config.record_log = true;
    let (mut cast, mut up) = (0, 0);
    for i in 0..20 {
        let (mut game, mut agents) = m.game(30, i).unwrap();
        play(&mut game, &mut agents);
        for e in game.log() {
            let LogEntry::Events(events) = e else { continue };
            for e in events {
                match e {
                    Event::Move(m) if m.to == Zone::Stack && m.face_down.is_some() => cast += 1,
                    Event::TurnFaceUp { .. } => up += 1,
                    _ => {}
                }
            }
        }
    }
    assert!(cast > 20 && up > 20, "{cast} cast, {up} turned face up");
}

#[test]
fn games_with_roles_and_stolen_creatures_keep_every_promise() {
    check_many(&matchup(KEEPING, KEEPING), 31, games(60), 15, None).unwrap();
}

#[test]
fn games_with_parts_of_cards_keep_every_promise() {
    check_many(&matchup(PARTS, PARTS), 47, games(60), 15, None).unwrap();
}
#[test]
fn games_with_attractions_keep_every_promise() {
    let mut m = matchup(VISITING, VISITING);
    for d in &mut m.decks {
        d.attractions = CardDb::fixtures().deck(ATTRACTIONS).unwrap();
    }
    check_many(&m, 49, games(60), 15, None).unwrap();
}
// [CR 902.1, 902.3]
#[test]
fn games_with_vanguards_keep_every_promise() {
    let all = CardDb::fixtures().deck(VANGUARDS).unwrap();
    for (i, two) in all.chunks(2).enumerate() {
        for (j, list) in [BEARS, KEEPING, TERMS].into_iter().enumerate() {
            let mut m = matchup(list, list);
            m.config.starting_life = None;
            for (d, card) in m.decks.iter_mut().zip(two) {
                d.vanguard = Some(card.clone());
            }
            check_many(&m, 180 + (3 * i + j) as u64, games(20), 15, None).unwrap();
        }
    }
}
// [CR 904.1, 904.12, 904.13]
#[test]
fn games_with_schemes_keep_every_promise() {
    let variants = [
        Config::archenemy(1),
        Config::archenemy(3),
        Config::supervillain_rumble(3),
        Config::archenemy_commander(2),
    ];
    let decks = [BEARS, TEAMS, KEEPING, SEVERAL_BLACK];
    for (i, rules) in variants.into_iter().enumerate() {
        let players = if rules.teams.is_empty() { 3 } else { rules.teams.len() };
        let mut m = table(&decks[..players]);
        for p in &rules.archenemies {
            m.decks[p.index()].schemes = CardDb::fixtures().deck(SCHEMES).unwrap();
        }
        m.config = rules;
        check_many(&m, 190 + i as u64, games(30), 12, None).unwrap();
    }
}
// [CR 901.2, 901.12, 901.14, 901.15]
#[test]
fn games_with_planes_keep_every_promise() {
    let one = Config { planechase: Some(PlanarDecks::One), ..Config::default() };
    let each = |rules| Config { planechase: Some(PlanarDecks::Each), ..rules };
    let variants = [
        (2, one.clone()),
        (4, one),
        (2, each(Config::default())),
        (4, each(Config::default())),
        (4, each(Config::two_headed_giant(2))),
        (4, each(Config { ranges: vec![1], ..Config::default() })),
        (8, each(Config::grand_melee())),
    ];
    let decks = [ROLLING, KEEPING, ROLLING, TERMS, ROLLING, BEARS, ROLLING, TEAMS];
    for (i, (players, rules)) in variants.into_iter().enumerate() {
        let mut m = table(&decks[..players]);
        for d in &mut m.decks {
            d.planes = CardDb::fixtures().deck(PLANES).unwrap();
        }
        m.config = rules;
        check_many(&m, 210 + i as u64, games(if players > 4 { 8 } else { 25 }), 12, None).unwrap();
    }
}
// [CR 407.2, 607.2n, 905.2b]
#[test]
fn games_for_ante_keep_every_promise() {
    let note = |card: &str, noted| DraftNote { card: card.into(), noted };
    for (i, players) in [2, 3].into_iter().enumerate() {
        let mut m = table(&vec![WAGERS; players]);
        m.config.ante = true;
        for d in &mut m.decks {
            let others = [(2, "Lightning Bolt"), (2, "Divination"), (4, "Hill Giant")];
            d.sideboard.extend(CardDb::fixtures().deck(&others).unwrap());
            d.notes = vec![
                note("Lurking Automaton", Noted::Number(3)),
                note("Garbage Fire", Noted::Number(4)),
                note("Regicide", Noted::Word("Green".into())),
                note("Noble Banneret", Noted::Word("Runeclaw Bear".into())),
                note("Paliano Vanguard", Noted::Word("Bear".into())),
                note("Smuggler Captain", Noted::Word("Jeweled Bird".into())),
            ];
        }
        check_many(&m, 220 + i as u64, games(60), 15, None).unwrap();
    }
}
// [CR 315.2, 905.4]
#[test]
fn games_with_conspiracies_keep_every_promise() {
    for (i, list) in [BEARS, KEEPING, TERMS, SKIPPING].into_iter().enumerate() {
        let mut m = matchup(list, list);
        for d in &mut m.decks {
            d.sideboard.extend(CardDb::fixtures().deck(CONSPIRACIES).unwrap());
        }
        check_many(&m, 200 + i as u64, games(25), 12, None).unwrap();
    }
}
#[test]
fn games_with_stickers_keep_every_promise() {
    let mut m = matchup(STICKERS, STICKERS);
    for d in &mut m.decks {
        d.stickers = mtg_cards::sticker_sheets().values().cloned().collect();
        d.attractions = CardDb::fixtures().deck(ATTRACTIONS).unwrap();
    }
    check_many(&m, 50, games(60), 15, None).unwrap();
}
#[test]
fn games_with_defined_terms_keep_every_promise() {
    check_many(&matchup(TERMS, TERMS), 51, games(60), 15, None).unwrap();
}
#[test]
fn games_with_sectors_and_named_copies() {
    check_many(&matchup(LEFTOVERS, LEFTOVERS), 52, games(60), 15, None).unwrap();
}
#[test]
fn games_with_permissions_and_choices_for_others() {
    check_many(&matchup(PERMITTING, PERMITTING), 53, games(60), 15, None).unwrap();
}
#[test]
fn games_of_chance() {
    check_many(&matchup(CHANCE, CHANCE), 48, games(60), 15, None).unwrap();
}

#[test]
fn games_with_replacement_effects_keep_every_promise() {
    check_many(&matchup(PREVENTING, PREVENTING), 41, games(60), 15, None).unwrap();
    check_many(&matchup(REPLACING, REPLACING), 42, games(60), 15, None).unwrap();
    check_many(&matchup(PREVENTING, REPLACING), 43, games(40), 15, None).unwrap();
}

#[test]
fn games_with_copies_keep_every_promise() {
    check_many(&matchup(COPIES, COPIES), 27, games(60), 15, None).unwrap();
    check_many(&matchup(COPIES, LAYERS_BLACK_RED_GREEN), 28, games(30), 15, None).unwrap();
}

#[test]
fn games_with_evasion_keep_every_promise() {
    check_many(&matchup(EVASION, EVASION), 19, games(60), 15, None).unwrap();
}

#[test]
fn games_with_combat_requirements_keep_every_promise() {
    check_many(&matchup(REQUIREMENTS, REQUIREMENTS), 20, games(60), 15, None).unwrap();
    check_many(&matchup(EVASION, REQUIREMENTS), 21, games(30), 15, None).unwrap();
}

#[test]
fn games_with_attack_triggers_keep_every_promise() {
    check_many(&matchup(ATTACKS, ATTACKS), 22, games(60), 15, None).unwrap();
    check_many(&matchup(ATTACKS, REQUIREMENTS), 23, games(30), 15, None).unwrap();
}

#[test]
fn games_with_continuous_effects_keep_every_promise() {
    // A few games go on for very long, with a lot on the battlefield.
    let short = |a, b| {
        let mut m = matchup(a, b);
        m.config.decision_limit = 2000;
        m
    };
    let (a, b) = (LAYERS_WHITE_BLUE, LAYERS_BLACK_RED_GREEN);
    check_many(&short(a, b), 24, games(60), 15, None).unwrap();
    check_many(&short(a, a), 25, games(30), 15, None).unwrap();
    check_many(&short(b, b), 26, games(30), 15, None).unwrap();
}

#[test]
fn games_with_triggers_keep_every_promise() {
    check_many(&matchup(TRIGGERS, TRIGGERS), 18, games(60), 15, None).unwrap();
}

#[test]
fn games_with_x_keep_every_promise() {
    // Soothsaying costs nothing if X is 0, so random players use it again and again.
    let mut m = matchup(EXES, EXES);
    m.config.decision_limit = 1500;
    check_many(&m, 17, games(60), 15, None).unwrap();
}

#[test]
fn games_with_auras_keep_every_promise() {
    check_many(&matchup(AURAS, AURAS), 16, games(60), 15, None).unwrap();
}

#[test]
fn games_with_permissions_keep_every_promise() {
    check_many(&matchup(PERMISSIONS, PERMISSIONS), 15, games(60), 15, None).unwrap();
}

#[test]
fn games_with_searches_keep_every_promise() {
    check_many(&matchup(LIBRARIES, LIBRARIES), 14, games(60), 15, None).unwrap();
}

#[test]
fn games_with_limits_keep_every_promise() {
    check_many(&matchup(LIMITS, LIMITS), 13, games(60), 15, None).unwrap();
}

#[test]
fn games_with_changing_costs_keep_every_promise() {
    check_many(&matchup(COSTS, COSTS), 11, games(60), 15, None).unwrap();
    check_many(&matchup(COSTS, MANA), 12, games(30), 15, None).unwrap();
}

#[test]
fn nothing_automatic_also_works() {
    let mut m = matchup(ALL, BEARS);
    m.config.auto_forced = false;
    check_many(&m, 2, games(30), 15, None).unwrap();
}

#[test]
fn results_do_not_depend_on_threads() {
    let m = matchup(BEARS, ALL);
    let one = m.play_many(3, 40, Some(1)).unwrap();
    assert_eq!(one, m.play_many(3, 40, Some(4)).unwrap());
    assert_ne!(one, m.play_many(4, 40, None).unwrap());
}

/// Probability of `k` hits when drawing `n` of `total` cards with `hits` hits.
fn hypergeometric(total: u64, hits: u64, n: u64, k: u64) -> f64 {
    let choose = |n: u64, k: u64| -> f64 {
        if k > n { 0.0 } else { (0..k).map(|i| (n - i) as f64 / (i + 1) as f64).product() }
    };
    choose(hits, k) * choose(total - hits, n - k) / choose(total, n)
}

/// Pearson's statistic for observed counts against expected probabilities,
/// pooling cells expected less than 10 times. Returns it with its degrees of freedom.
fn chi_square(counts: &[u64], p: &[f64]) -> (f64, f64) {
    let n: u64 = counts.iter().sum();
    let (mut cells, mut rest) = (vec![], (0.0, 0.0));
    for (c, p) in counts.iter().zip(p) {
        let expected = p * n as f64;
        if expected >= 10.0 {
            cells.push((*c as f64, expected));
        } else {
            rest = (rest.0 + *c as f64, rest.1 + expected);
        }
    }
    if rest.1 > 0.0 {
        cells.push(rest);
    }
    let x = cells.iter().map(|(o, e)| (o - e).powi(2) / e).sum();
    (x, cells.len() as f64 - 1.0)
}

/// Far beyond any sensible significance level (about five standard deviations).
fn plausible((x, df): (f64, f64)) -> bool {
    x < df + 5.0 * (2.0 * df).sqrt() + 10.0
}

// [CR 103.3, 103.5, 504.1]
#[test]
fn opening_hands_and_draws_match_the_hypergeometric_distribution() {
    use mtg_engine::{
        Game,
        decision::{Answer, Kind, Reason},
    };
    let deck = CardDb::fixtures().deck(&[(17, "Forest"), (23, "Craw Wurm")]).unwrap();
    let n = 20_000;
    // Lands in both opening hands, and among the first 10 cards player 1 sees: going
    // second, that is by their third main phase.
    let game = |seed| {
        let first = First::Player(PlayerId(0));
        let config = Config { seed, first, auto_forced: false, ..Config::default() };
        let mut g = Game::new(config, vec![deck.clone(), deck.clone()]).unwrap();
        let lands = |g: &Game, p: usize, zone| {
            let ids = g.zone(zone, PlayerId(p as u8)).iter();
            ids.filter(|o| &*g.chars(**o).name == "Forest").count()
        };
        let mut hands = [0; 2];
        while let Some(d) = g.run().cloned() {
            if d.reason == Reason::Mulligan && d.player == PlayerId(0) {
                hands = [0, 1].map(|p| lands(&g, p, Zone::Hand));
            }
            if g.turn().number == 6 && g.turn().step == Step::PrecombatMain {
                break;
            }
            // Keep, and never do anything.
            let a = match &d.kind {
                Kind::YesNo => Answer::YesNo(false),
                Kind::Choose { .. } => Answer::Choose(0),
                Kind::Select { from, min, .. } => Answer::Select(from[..*min].to_vec()),
                Kind::Attack(_) => Answer::Attack(vec![]),
                Kind::Block(_) => Answer::Block(vec![]),
                k => panic!("{k:?}"),
            };
            g.submit(a).unwrap();
        }
        assert_eq!(g.result(), None);
        let seen = [Zone::Hand, Zone::Graveyard].map(|z| lands(&g, 1, z));
        (hands, seen.iter().sum::<usize>())
    };
    let results: Vec<_> = (0..n).into_par_iter().map(game).collect();
    let mut opening = [[0; 8]; 2];
    let mut later = [0; 11];
    for (hands, seen) in results {
        for (counts, lands) in opening.iter_mut().zip(hands) {
            counts[lands] += 1;
        }
        later[seen] += 1;
    }
    let p: Vec<f64> = (0..=7).map(|k| hypergeometric(40, 17, 7, k)).collect();
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    for counts in &opening {
        assert_eq!(counts.iter().sum::<u64>(), n);
        assert!(plausible(chi_square(counts, &p)), "{counts:?}");
    }
    let p: Vec<f64> = (0..=10).map(|k| hypergeometric(40, 17, 10, k)).collect();
    assert!(plausible(chi_square(&later, &p)), "{later:?}");
}

// Commanders, and cards that refer to them. The commanders are in the decks as well, so that all
// that the tests of single cards need is here.
const LED_BY_ANYBODY: &[(usize, &str)] = &[
    (8, "Command Tower"),
    (4, "War Room"),
    (3, "Command Beacon"),
    (6, "Forest"),
    (4, "Island"),
    (4, "Mountain"),
    (2, "Isamaru, Hound of Konda"),
    (2, "Rograkh, Son of Rohgahh"),
    (2, "The Prismatic Piper"),
    (2, "Pir, Imaginative Rascal"),
    (3, "Toothy, Imaginary Friend"),
    (2, "Bjorna, Nightfall Alchemist"),
    (2, "Wilson, Refined Grizzly"),
    (3, "Raised by Giants"),
    (2, "Clara Oswald"),
    (2, "Freyalise, Llanowar's Fury"),
    (4, "Loyal Drake"),
    (4, "Clone"),
    (2, "Body Double"),
    (2, "Ixidron"),
    (2, "Bosh, Iron Golem"),
    (3, "Civilized Scholar"),
    (2, "Wort, the Raidmother"),
    (2, "Faceless One"),
    (2, "Tolabow, Loch Rascal"),
    (3, "Seven Dwarves"),
    (3, "Fierce Guardianship"),
    (4, "Memnite"),
];
const LED_BY_BIRDS: &[(usize, &str)] = &[
    (12, "Command Tower"),
    (4, "Plains"),
    (4, "Forest"),
    (4, "Island"),
    (2, "Derevi, Empyrial Tactician"),
    (4, "Commander's Insignia"),
    (4, "Loyal Drake"),
    (4, "Mind Control"),
    (4, "Unsummon"),
    (4, "Llanowar Elves"),
    (4, "Runeclaw Bear"),
    (4, "Assault Griffin"),
    (3, "Seluma, Light of Aysen"),
];
const LED_BY_VAMPIRES: &[(usize, &str)] = &[
    (12, "Command Tower"),
    (6, "Swamp"),
    (3, "Path of Ancestry"),
    (3, "Command Beacon"),
    (2, "Edgar Markov"),
    (2, "Yuriko, the Tiger's Shadow"),
    (4, "Achilles Davenport"),
    (4, "Hired Poisoner"),
    (5, "Relentless Rats"),
    (4, "Nightdrinker Moroii"),
    (4, "Terror"),
    (4, "Lightning Bolt"),
    (4, "Memnite"),
];

type Leaders<'a> = &'a [(&'a str, Option<Color>)];

/// Each deck with its commanders.
fn led(kind: CommanderGame, decks: &[(&[(usize, &str)], Leaders)]) -> Matchup {
    let lists: Vec<_> = decks.iter().map(|(list, _)| *list).collect();
    let mut m = table(&lists);
    m.config = Config { commander: Some(kind), starting_life: Some(25), ..Config::default() };
    for (deck, (_, leaders)) in m.decks.iter_mut().zip(decks) {
        let leader = |(name, color): &(&str, Option<Color>)| Leader {
            card: CardDb::fixtures().find(name).unwrap(),
            color: *color,
        };
        deck.commanders = leaders.iter().map(leader).collect();
    }
    m
}

#[test]
fn games_with_commanders_keep_every_promise() {
    let birds = [("Derevi, Empyrial Tactician", None)];
    let vampires = [("Edgar Markov", None)];
    let partners = [("The Prismatic Piper", Some(Color::Blue)), ("Rograkh, Son of Rohgahh", None)];
    let friends = [("Pir, Imaginative Rascal", None), ("Toothy, Imaginary Friend", None)];
    let m = led(
        CommanderGame::Commander,
        &[
            (LED_BY_ANYBODY, &partners),
            (LED_BY_BIRDS, &birds),
            (LED_BY_VAMPIRES, &vampires),
            (LED_BY_ANYBODY, &friends),
        ],
    );
    let out = check_many(&m, 210, games(30), 15, None).unwrap();
    assert!(out.iter().all(|o| !matches!(o.result, GameResult::Aborted(_))));
    let ninja = [("Yuriko, the Tiger's Shadow", None)];
    let m = led(CommanderGame::Brawl, &[(LED_BY_BIRDS, &birds), (LED_BY_VAMPIRES, &ninja)]);
    check_many(&m, 211, games(60), 15, None).unwrap();
}
