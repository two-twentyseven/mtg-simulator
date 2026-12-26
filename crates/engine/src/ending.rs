//! Ending turns and phases, and controlling other players during a turn. CR 724, 725.

use serde::{Deserialize, Serialize};

use crate::{
    card::{Ability, Phase},
    event::{Event, MoveCause, simple_move},
    frame::{Frame, StepStage},
    kinds::Has,
    resolve::Run,
    state::{Game, ObjKind, Planned, PlayerSet, Step, Zone},
    types::PlayerId,
};

/// What an effect ends.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Ending {
    /// [CR 725.1]
    Turn,
    /// [CR 725.2]
    Combat,
}

impl Game {
    /// Do that while `f` resolves. Any instructions after this one are followed once the stack is
    /// empty. [CR 725.1, 725.2]
    pub(crate) fn end_turn(&mut self, f: Box<Run>, what: Ending) {
        // [CR 725.2g]
        if what == Ending::Combat && self.turn.step.kind() != Phase::Combat {
            return self.frames.push(Frame::Run(f));
        }
        // [CR 725.1a, 725.2a]
        self.triggered.clear();
        // Nothing that was going on in this step continues.
        let step = |f: &Frame| matches!(f, Frame::Step(_));
        if let Some(i) = self.frames.iter().rposition(step) {
            self.frames.truncate(i);
        }
        self.frames.push(Frame::Ending(what));
        // [CR 725.1c, 725.2c]
        self.push_check(true);
        self.frames.push(Frame::Run(f));
        // Abilities aren't represented by cards, so they cease to exist. [CR 725.1b, 725.2b]
        let exiled = self.stack.iter().rev().map(|o| match self.obj(*o).kind {
            ObjKind::Ability(_) => Event::Cease { obj: *o },
            _ => simple_move(*o, Zone::Exile, MoveCause::Effect),
        });
        let exiled = exiled.collect();
        self.propose(exiled);
    }

    /// The step ends, and with it the phase or everything up to the cleanup step.
    /// [CR 725.1d, 725.1e, 725.1f, 725.2d, 725.2e, 725.2f]
    pub(crate) fn step_ending(&mut self, what: Ending) {
        let (step, phase) = (self.turn.step, self.turn.phase);
        let queue = &mut self.turn.queue;
        match what {
            Ending::Turn => {
                let last = queue.iter().rfind(|s| s.step == Step::Cleanup).copied();
                queue.clear();
                queue.push_back(last.unwrap_or(Planned { step: Step::Cleanup, phase }));
            }
            Ending::Combat => queue.retain(|s| s.phase != phase),
        }
        self.frames.push(Frame::Step(StepStage::End));
        if step.kind() == Phase::Combat && step != Step::EndCombat {
            self.propose(vec![Event::CombatEnds]);
        }
    }

    /// Who makes the choices of this player. Nothing else changes: costs are paid with what that
    /// player has. The last effect to be created counts.
    /// Who controls a player controls their team if it shares its turns.
    /// [CR 724.1, 724.1a, 724.2, 724.3, 724.5a, 724.5, 724.8, 724.9, 805.8]
    pub fn decider(&self, p: PlayerId) -> PlayerId {
        let turn = self.turn_control(p).map(|(by, at)| (at, by));
        let others = self.working(&[Has::ControlPlayers]).filter_map(|w| {
            let Ability::ControlPlayers { who, searching, only_if } = w.ability else {
                return None;
            };
            let s = w.scope();
            let whom = self.ref_players(who, &s);
            let about = |q: &PlayerId| (!searching || self.is_searching(*q)) && whom.contains(q);
            let so = self.side(p).iter().any(about)
                && only_if.as_ref().is_none_or(|c| self.holds(c, &s));
            let since = w.lasting.map_or_else(|| self.obj(w.source).timestamp, |e| e.timestamp);
            so.then_some((since, w.you))
        });
        others.chain(turn).max_by_key(|(at, _)| *at).map_or(p, |(_, by)| by)
    }
    /// This player's turn begins. Whoever was to control them does now, until the next turn
    /// begins: the last one, if there are several. [CR 724.1, 724.1a, 724.1b]
    pub(crate) fn take_control(&mut self, active: PlayerId) {
        self.share_knowledge();
        let team = self.side(active);
        let mine = |(who, ..): &&(PlayerId, PlayerId, u64)| team.contains(who);
        self.in_control = self.to_control.iter().rfind(mine).map(|(_, by, at)| (*by, *at));
        self.to_control.retain(|(who, ..)| !team.contains(who));
    }
    /// Who controls another player sees what that player sees in the game, and then knows it.
    /// [CR 724.4]
    pub(crate) fn share_knowledge(&mut self) {
        for who in self.apnap().collect::<Vec<_>>() {
            let by = self.decider(who);
            if by == who {
                continue;
            }
            let new = |o: &&crate::state::Object| {
                o.zone != Zone::Outside && o.known_by.contains(who) && !o.known_by.contains(by)
            };
            let new: Vec<_> = self.objects.iter().filter(new).map(|o| o.id).collect();
            self.show(&new, PlayerSet::one(by));
        }
    }
}
