//! Agents and batch simulation.

pub mod agent;
pub mod check;
pub mod heuristic;
pub mod quick;
pub mod run;
pub mod search;
pub mod worth;

pub use agent::{Agent, AgentKind, RandomAgent, Seat};
pub use run::{Matchup, Outcome, Position, play, replay};
