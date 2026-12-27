use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use wordperch_contract::types::PluginUpdate;
use wordperch_core::language::Language;

use super::rows::Row;
use crate::api::marketplace::why::Trouble;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Program,
    Plugin,
    Stopped(Trouble),
    Cancelled,
}

#[derive(Debug)]
struct Try {
    turn: u64,
    of: String,
    shown: PluginUpdate,
    stage: Stage,
}

#[derive(Debug, Default)]
struct Tries {
    turns: u64,
    by_program: BTreeMap<String, Try>,
}

#[derive(Debug, Default)]
pub(in crate::api) struct Updating(Mutex<Tries>);

#[derive(Debug)]
pub(in crate::api::marketplace) struct Underway {
    pub(in crate::api::marketplace) shown: PluginUpdate,
    pub(in crate::api::marketplace) on_the_plugin: bool,
}

impl Updating {
    fn held(&self) -> MutexGuard<'_, Tries> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(in crate::api) fn under_way(&self) -> bool {
        self.held().by_program.values().any(Try::runs)
    }

    pub(super) fn begin(&self, program: &str, row: &Row) -> Option<u64> {
        let mut held = self.held();
        if held.by_program.get(program).is_some_and(Try::runs) {
            return None;
        }
        held.turns += 1;
        let turn = held.turns;
        let started = Try {
            turn,
            of: row.key(),
            shown: row.shown.clone(),
            stage: Stage::Program,
        };
        held.by_program.insert(program.to_owned(), started);
        drop(held);
        Some(turn)
    }

    pub(super) fn reach_the_plugin(&self, program: &str, turn: u64) -> bool {
        let mut held = self.held();
        let mine = held
            .by_program
            .get_mut(program)
            .filter(|one| one.turn == turn && one.runs());
        mine.is_some_and(|one| {
            one.stage = Stage::Plugin;
            true
        })
    }

    pub(super) fn end(&self, program: &str, turn: u64, problem: Option<Trouble>) {
        let mut held = self.held();
        let Some(mine) = held.by_program.get_mut(program).filter(|one| one.turn == turn) else {
            return;
        };
        match problem {
            Some(problem) if mine.stage != Stage::Cancelled => mine.stage = Stage::Stopped(problem),
            _ => drop(held.by_program.remove(program)),
        }
    }

    pub(super) fn superseded(&self, program: &str, turn: u64) -> bool {
        self.held().by_program.get(program).is_some_and(|one| one.turn != turn)
    }

    pub(in crate::api::marketplace) fn cancel(&self, program: &str) -> bool {
        let mut held = self.held();
        let waiting = held
            .by_program
            .get_mut(program)
            .filter(|one| one.stage == Stage::Program);
        waiting.is_some_and(|one| {
            one.stage = Stage::Cancelled;
            true
        })
    }

    pub(in crate::api::marketplace) fn underway(&self, program: &str) -> Option<Underway> {
        let held = self.held();
        let running = held.by_program.get(program).filter(|one| one.runs())?;
        Some(Underway {
            shown: running.shown.clone(),
            on_the_plugin: running.stage == Stage::Plugin,
        })
    }

    pub(super) fn running(&self) -> Vec<String> {
        let held = self.held();
        let running = held.by_program.iter().filter(|(_, one)| one.runs());
        running.map(|(program, _)| program.clone()).collect()
    }

    pub(in crate::api::marketplace) fn problem(
        &self,
        program: &str,
        version: &str,
        language: Language,
    ) -> Option<String> {
        let held = self.held();
        let stopped = held.by_program.get(program).filter(|one| one.shown.to == version)?;
        stopped.problem(language)
    }

    pub(in crate::api::marketplace) fn last_problem(&self, program: &str, language: Language) -> Option<String> {
        self.held().by_program.get(program)?.problem(language)
    }

    pub(super) fn problem_of(&self, program: &str, row: &Row, language: Language) -> Option<String> {
        let held = self.held();
        let stopped = held.by_program.get(program).filter(|one| one.of == row.key())?;
        stopped.problem(language)
    }
}

impl Try {
    fn runs(&self) -> bool {
        matches!(self.stage, Stage::Program | Stage::Plugin)
    }

    fn problem(&self, language: Language) -> Option<String> {
        match &self.stage {
            Stage::Stopped(problem) => Some(problem.words(language)),
            Stage::Program | Stage::Plugin | Stage::Cancelled => None,
        }
    }
}
