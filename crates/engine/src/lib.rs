//! The rules core. Pure: no I/O, no clock, no globals, and no randomness other
//! than the generator stored in each game. See docs/ARCHITECTURE.md.
//!
//! ```text
//! let mut game = Game::new(config, decks)?;
//! while let Some(decision) = game.run() {
//!     let answer = ...;
//!     game.submit(answer)?;
//! }
//! game.result()
//! ```

pub mod actions;
mod announce;
mod ante;
pub mod card;
pub mod casual;
mod chance;
mod combat;
pub mod commanders;
mod daytime;
pub mod decision;
pub mod decks;
pub mod drafts;
pub mod dungeons;
pub mod ending;
pub mod eval;
pub mod event;
pub mod expansions;
mod face_down;
mod faces;
mod frame;
mod game;
pub mod history;
pub mod keywords;
mod kinds;
pub mod layers;
pub mod leaving;
mod limits;
pub mod markers;
pub mod merged;
pub mod names;
pub mod new_games;
pub mod observe;
pub mod pairing;
pub mod phasing;
pub mod planes;
mod prepare;
mod reach;
mod repeat;
pub mod replace;
mod resolve;
pub mod rng;
mod sagas;
mod sectors;
mod shared;
pub mod state;
pub mod stickers;
mod subtypes;
pub mod teams;
mod terms;
pub mod token;
mod total;
mod trigger;
pub mod types;
pub mod view;
pub mod words;

pub use commanders::Leader;
pub use game::{Deck, GameBuilder, Leads, PlacedFaceDown, PlacedOn, Placement};
pub use shared::Shared;
pub use state::Game;
