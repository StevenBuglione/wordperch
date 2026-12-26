use std::collections::BTreeMap;

use wordperch_manager_api::{BooksAnswer, Code, LibraryState, Problem, SetupFacts};

use super::{Computer, Home};

const CODE_LOOKS: u32 = 450;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    Owns,
    MakesAccount,
    ChoosesBooks,
}

#[derive(Debug, Default)]
pub(crate) struct Visit {
    looks: u32,
    code_ends: Option<u32>,
    account: bool,
    pub(crate) library: Option<LibraryState>,
    plans: BTreeMap<u32, Act>,
}

impl Visit {
    pub(crate) fn looks(&self) -> u32 {
        self.looks
    }

    pub(crate) fn is_given_a_code(&mut self) {
        self.code_ends = Some(self.looks + CODE_LOOKS);
    }
}

impl Computer {
    pub(crate) fn time_passes(&self) {
        let mut state = self.inner();
        state.visit.looks += 1;
        let looks = state.visit.looks;
        match state.visit.plans.remove(&looks) {
            Some(Act::Owns) => {
                assert!(
                    state.visit.code_ends.is_some_and(|ends| ends > looks),
                    "the code is out of date"
                );
                state.owner = Some("ada");
            }
            Some(Act::MakesAccount) => state.visit.account = true,
            Some(Act::ChoosesBooks) => state.visit.library = Some(LibraryState::Connected),
            None => {}
        }
        drop(state);
        self.tailnet_moves(looks);
    }

    pub(crate) fn setup_facts(&self) -> String {
        let state = self.inner();
        let visit = &state.visit;
        serde_json::to_string(&SetupFacts {
            owner: state.owner.is_some(),
            account: visit.account,
            library: visit.library.unwrap_or(LibraryState::Missing),
            code_until: visit
                .code_ends
                .filter(|ends| *ends > visit.looks && state.owner.is_none())
                .map(i64::from),
        })
        .unwrap()
    }

    pub(crate) fn add_books(&self, folder: &str) -> String {
        let answer = match folder {
            "/nothing" => BooksAnswer::Refused(Problem::new(Code::BooksRefused, "/nothing isn't a folder.")),
            _ if self.inner().visit.library == Some(LibraryState::Connected) => BooksAnswer::Already {
                name: "Novels".to_owned(),
            },
            _ => {
                self.inner().visit.library = Some(LibraryState::Connected);
                BooksAnswer::Added {
                    name: "Novels".to_owned(),
                    books: 3,
                    audiobooks: false,
                }
            }
        };
        serde_json::to_string(&answer).unwrap()
    }
}

impl Home {
    pub(crate) fn person(&self, plans: &[(u32, Act)]) {
        let mut state = self.computer.inner();
        let now = state.visit.looks;
        state.visit.plans = plans.iter().map(|(after, act)| (now + after, *act)).collect();
    }

    pub(crate) fn looks(&self) -> u32 {
        self.computer.inner().visit.looks
    }
}
