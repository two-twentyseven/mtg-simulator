//! What one player can see. Agents get this, never the `Game`.

use crate::stickers::Sticker;
use crate::{
    card::{Chosen, Slot},
    decision::Decision,
    state::*,
    types::{CardType, Counters, Entity, ManaType, ObjId, PlayerId, Sector, TimeOfDay, Title},
    view::Chars,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub viewer: PlayerId,
    pub turn: u32,
    /// Whose turn it is. If a team shares it, the team's primary player. [CR 805.2, 805.4a]
    pub active: PlayerId,
    pub step: Step,
    /// Whether it is day or night, if it is either. [CR 732.1]
    pub time: Option<TimeOfDay>,
    /// [CR 726.1, 727.1]
    pub monarch: Option<PlayerId>,
    pub initiative: Option<PlayerId>,
    /// The one opponent who can be attacked this combat, if the active player has to choose one.
    /// [CR 507.1]
    pub defending: Option<PlayerId>,
    pub players: Vec<PlayerView>,
    pub battlefield: Vec<ObjectView>,
    /// Permanents that are phased out. [CR 702.26b]
    pub phased_out: Vec<ObjectView>,
    /// Bottom first; the last resolves next.
    pub stack: Vec<ObjectView>,
    pub exile: Vec<ObjectView>,
    /// [CR 407.2]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ante: Vec<ObjectView>,
    /// Emblems and dungeons. [CR 114.1, 309.2b]
    pub command: Vec<ObjectView>,
    pub combat: Vec<Attacker>,
    /// The number of the turn marker whose turn all of this is about, if there are several turns
    /// at the same time, and the turns of the others. [CR 807.4]
    #[serde(default, skip_serializing_if = "crate::card::is_zero")]
    pub marker: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_turns: Vec<TurnView>,
    /// What players have chosen so far for something that will happen to all of it at
    /// the same time, as far as the viewer can tell which it is. [CR 101.4a, 101.4b]
    pub chosen: Vec<ObjId>,
    /// The two piles that a player chooses from now, as far as the viewer can tell. [CR 700.3]
    pub piles: Vec<Vec<ObjId>>,
    /// The pending decision, if it is this player's to make.
    pub decision: Option<Decision>,
    /// If this is a subgame, the game that goes on after it. [CR 730.1a]
    pub main: Option<Box<Observation>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlayerView {
    pub life: i32,
    pub counters: Counters,
    pub hand_size: usize,
    /// [CR 401.3]
    pub library_size: usize,
    /// How many cards there are in their Attraction deck. [CR 718.2]
    pub attraction_deck_size: usize,
    /// How many cards there are in their scheme deck. [CR 904.3]
    #[serde(default, skip_serializing_if = "is_none_there")]
    pub scheme_deck_size: usize,
    /// In the one that everybody uses if there is only one.
    #[serde(default, skip_serializing_if = "is_none_there")]
    pub planar_deck_size: usize,
    /// How often they have rolled the planar die as a special action this turn.
    #[serde(default, skip_serializing_if = "crate::card::is_zero")]
    pub planar_rolls: u32,
    /// The cards in hand the viewer knows; all of them, for their own hand.
    /// Unknown cards are only counted, because their ids would show how long
    /// each has been there.
    pub hand: Vec<ObjectView>,
    /// Known cards in the library, with their distance from the top (0 is the top).
    pub library: Vec<(usize, ObjectView)>,
    pub graveyard: Vec<ObjectView>,
    /// The cards outside the game that the viewer knows: their own sideboard.
    pub sideboard: Vec<ObjectView>,
    /// The stickers they have access to, which everybody knows, in the order of
    /// `Choice::Sticker`. [CR 123.2c]
    pub stickers: Vec<StickerView>,
    /// What they noted while they drafted. [CR 905.2b]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<crate::drafts::DraftNote>,
    /// Unspent mana, which everybody knows. [CR 106.4a, 106.4b]
    pub mana: Vec<ManaType>,
    /// [CR 702.179b]
    pub speed: Option<u32>,
    /// How often the Ring has tempted them. [CR 701.54c]
    pub tempted: u32,
    /// The room of a dungeon that they are in. The dungeon is in the command zone. [CR 309.4]
    pub room: Option<Arc<str>>,
    /// The dungeons they have completed. [CR 309.7]
    pub completed: Vec<Arc<str>>,
    /// "CitysBlessing", "EnduringStory". [CR 702.131c, 702.195b]
    pub designations: crate::types::Designations,
    pub lands_played: u32,
    pub mulligans: u32,
    pub lost: Option<LossReason>,
    /// The names of the cards that they had face down when they left the game, which everybody
    /// saw then. [CR 702.143f, 708.9]
    pub shown: Vec<Arc<str>>,
    /// The commanders of their deck. [CR 903.3]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commanders: Vec<LeaderView>,
    /// Their team, if there are teams. [CR 102.3]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<u8>,
    /// [CR 809.2]
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub emperor: bool,
    /// The players within their range of influence, themselves included. [CR 801.2]
    pub reach: Vec<PlayerId>,
}

/// Another turn that goes on at the same time, or waits to begin. [CR 807.4, 807.4d, 807.5]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TurnView {
    pub marker: u8,
    pub player: PlayerId,
    pub waits: bool,
    pub step: Step,
    pub stack: Vec<ObjectView>,
    pub combat: Vec<Attacker>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct StickerView {
    pub sticker: Arc<Sticker>,
    /// What it is on.
    pub on: Option<ObjId>,
}

/// What everybody knows about a commander.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LeaderView {
    pub name: Arc<str>,
    /// How often its owner has cast it from the command zone. [CR 903.8]
    pub casts: u32,
    /// How much combat damage it has dealt to each player. [CR 903.10a]
    pub dealt: Vec<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ObjectView {
    pub id: ObjId,
    pub owner: PlayerId,
    pub controller: Option<PlayerId>,
    pub chars: Arc<Chars>,
    pub face_down: bool,
    /// Which of its sets of characteristics it has: 0 for the ordinary one, or n for the nth
    /// of `chars.other` as it is in other zones: a back face, an Adventure, or a half.
    /// [CR 709.3b, 712.6d, 716.3b]
    pub side: u8,
    /// [CR 110.5, 710.3]
    pub flipped: bool,
    /// The names of the cards that represent it, if there are several. [CR 713.5c]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Arc<str>>,
    /// A commander, as far as the viewer can tell. [CR 903.3]
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub commander: bool,
    /// It is prepared: a copy of its prepare spell is in exile. [CR 723.3a]
    pub prepared: bool,
    /// The sector it is in. [CR 702.158b]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sector: Option<Sector>,
    /// Which halves of a Room are unlocked: 1 for the left one and 2 for the right one.
    /// [CR 709.5c]
    pub doors: u8,
    /// All of a Room or flip card on the battlefield, whatever is locked or flipped.
    pub whole: Option<Arc<Chars>>,
    /// What it would be face up, if it is face down and the viewer may know, with all its
    /// faces. [CR 708.5, 712.4]
    pub face: Option<Arc<Chars>>,
    pub tapped: bool,
    /// What it is attached to. [CR 303.4b]
    pub attached: Option<Entity>,
    /// Of a battle.
    pub protector: Option<PlayerId>,
    pub damage: u32,
    pub counters: Counters,
    /// The card names that have been chosen for it. Of a conspiracy that is face down, only
    /// its controller knows them. [CR 702.106b]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<Arc<str>>,
    /// The results stored on it: how many sides each die had, and its result. [CR 706.8a]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dice: Vec<(u32, i32)>,
    /// It is a token rather than a card. [CR 111.1]
    pub token: bool,
    pub summoning_sick: bool,
    /// For spells and abilities on the stack.
    pub announced: Option<AnnouncedView>,
}

/// What everyone was told about a spell or ability. [CR 601.2b, 601.2c]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AnnouncedView {
    /// The source, for an ability. [CR 113.7]
    pub source: Option<ObjId>,
    /// Positions of the chosen modes.
    pub modes: Vec<usize>,
    pub x: Option<i32>,
    /// For each instance of the word "target", in order.
    pub targets: Vec<Vec<Entity>>,
    /// Shares of a divided amount, parallel to `targets`.
    pub divided: Vec<Vec<u32>>,
    /// How often each optional cost is paid.
    pub paid: BTreeMap<Slot, u32>,
}

fn is_none_there(n: &usize) -> bool {
    *n == 0
}

impl Game {
    /// Everything `viewer` is allowed to know. [CR 400.2, 401.2, 402.3]
    pub fn observe(&self, viewer: PlayerId) -> Observation {
        let view = |id: &ObjId| {
            let o = self.obj(*id);
            ObjectView {
                id: *id,
                owner: o.owner,
                controller: o.controller,
                chars: self.chars_arc(*id),
                face_down: o.face_down.is_some(),
                side: o.side,
                names: (o.linked.values().flat_map(|l| l.words.values()))
                    .filter(|_| o.face_down.is_none() || o.known_by.contains(viewer))
                    .filter_map(|w| if let Chosen::Named(n) = w { Some(n.clone()) } else { None })
                    .collect(),
                dice: o.linked.values().flat_map(|l| l.dice.iter().copied()).collect(),
                flipped: o.flipped,
                parts: self.parts(o).iter().map(|p| self.part_name(o, p, viewer)).collect(),
                commander: self.is_commander(o.id)
                    && (o.face_down.is_none() || o.known_by.contains(viewer)),
                prepared: o.prepared.is_some(),
                sector: o.sector,
                doors: o.doors,
                whole: self.whole(o).cloned(),
                face: (o.face_down.is_some() && o.known_by.contains(viewer))
                    .then(|| self.face_up_chars(o).clone()),
                tapped: o.tapped,
                attached: o.attached,
                protector: o.protector,
                damage: o.damage,
                counters: o.counters.clone(),
                token: o.kind.is_token(),
                summoning_sick: o.zone == Zone::Battlefield
                    && self.chars(*id).is(CardType::Creature)
                    && self.is_summoning_sick(*id),
                announced: o.announced.as_ref().map(|a| AnnouncedView {
                    source: match &o.kind {
                        ObjKind::Ability(x) => Some(x.source),
                        _ => None,
                    },
                    modes: a.modes.clone(),
                    x: a.x,
                    targets: a.parts.iter().flat_map(|p| p.targets.clone()).collect(),
                    divided: a.parts.iter().flat_map(|p| p.divided.clone()).collect(),
                    paid: a.paid.clone(),
                }),
            }
        };
        let known = |id: &ObjId| self.obj(*id).known_by.contains(viewer);
        let all = |ids: &[ObjId]| ids.iter().map(view).collect::<Vec<_>>();
        Observation {
            viewer,
            turn: self.turn.number,
            active: self.turn.active,
            step: self.turn.step,
            time: self.time,
            monarch: self.titles.get(&Title::Monarch).copied(),
            initiative: self.titles.get(&Title::Initiative).copied(),
            defending: self.turn.defending,
            players: self
                .players
                .iter()
                .enumerate()
                .map(|(n, p)| PlayerView {
                    life: p.life,
                    counters: p.counters.clone(),
                    hand_size: p.hand.len(),
                    library_size: p.library.len(),
                    attraction_deck_size: p.attractions.len(),
                    scheme_deck_size: p.schemes.len(),
                    planar_deck_size: self.zone(Zone::Planes, PlayerId(n as u8)).len(),
                    planar_rolls: p.planar_rolls,
                    hand: p.hand.iter().filter(|o| known(o)).map(view).collect(),
                    library: (p.library.iter().rev().enumerate())
                        .filter(|(_, o)| known(o))
                        .map(|(i, o)| (i, view(o)))
                        .collect(),
                    graveyard: all(&p.graveyard),
                    sideboard: p.outside.iter().filter(|o| known(o)).map(view).collect(),
                    notes: p.notes.clone(),
                    stickers: (p.stickers.iter().enumerate())
                        .map(|(i, sticker)| StickerView {
                            sticker: sticker.clone(),
                            on: self.stuck_on(PlayerId(n as u8), i),
                        })
                        .collect(),
                    mana: p.mana.iter().map(|m| m.kind).collect(),
                    speed: p.speed,
                    tempted: p.tempted,
                    room: self.room(PlayerId(n as u8)).cloned(),
                    completed: p.completed.clone(),
                    designations: p.designations,
                    lands_played: p.lands_played,
                    mulligans: p.mulligans,
                    lost: p.lost,
                    shown: p.left.as_ref().map(|l| l.shown.clone()).unwrap_or_default(),
                    commanders: (self.leaders(PlayerId(n as u8)).iter())
                        .filter_map(|c| Some((c, c.leads?)))
                        .map(|(c, id)| LeaderView {
                            name: c.def.name.clone(),
                            casts: p.casts.get(&id).copied().unwrap_or(0),
                            dealt: (self.players.iter())
                                .map(|q| q.dealt_by.get(&id).copied().unwrap_or(0))
                                .collect(),
                        })
                        .collect(),
                    team: self.config.team_of(PlayerId(n as u8)),
                    emperor: self.is_emperor(PlayerId(n as u8)),
                    reach: {
                        let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
                        all.filter(|q| p.reach.contains(*q)).collect()
                    },
                })
                .collect(),
            battlefield: all(&self.battlefield),
            phased_out: all(&self.phased_out),
            stack: all(&self.stack),
            // In the order in which they were exiled, each its own object. [CR 702.143e]
            exile: all(&self.exile),
            ante: all(&self.ante),
            command: all(&self.command),
            combat: self.turn.attackers.clone(),
            marker: self.marker().into(),
            other_turns: (self.turns_away())
                .map(|(m, a)| TurnView {
                    marker: m.number,
                    player: m.holder,
                    waits: !m.going,
                    step: a.turn.step,
                    stack: all(&a.stack),
                    combat: a.turn.attackers.clone(),
                })
                .collect(),
            chosen: self.chosen_so_far().iter().copied().filter(known).collect(),
            piles: (self.piles().iter())
                .map(|p| p.iter().filter_map(|e| e.object()).filter(known).collect())
                .collect(),
            decision: self.decision().filter(|d| d.decider == viewer).cloned(),
            main: self.main.as_ref().map(|m| Box::new(m.game.observe(viewer))),
        }
    }
}
