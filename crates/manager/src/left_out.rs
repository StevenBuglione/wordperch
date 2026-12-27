use std::path::Path;

use serde::Deserialize;
use wordperch_manager_api::Problem;

use crate::install::note;
use crate::operation::Operation;
use crate::record::Installation;
use crate::{Host, Installer};

#[derive(Debug, Deserialize)]
struct Said {
    returned: u64,
    kinds: Vec<String>,
    waiting: bool,
}

impl<H: Host> Installer<H> {
    pub(crate) fn return_left_out(&self, operation: &mut Operation, record: &mut Installation) -> Result<(), Problem> {
        for id in record.waiting.clone() {
            let kept = self.place.kept().join(&id);
            let waits = kept.is_dir() && self.still_waits(operation, record, &kept);
            self.note_down(operation)?;
            if !waits {
                record.waiting.retain(|held| *held != id);
                self.save(record)?;
            }
        }
        Ok(())
    }

    fn still_waits(&self, operation: &mut Operation, record: &Installation, kept: &Path) -> bool {
        let asked = self.ask_for_left_out(operation, record, kept);
        self.host.passed(operation.step, "added");
        match asked {
            Ok(said) => {
                operation.returned += said.returned;
                operation
                    .notes
                    .extend(back_again(&said).map(|words| note(words, None, false)));
                said.waiting
            }
            Err(why) => {
                let words = format!(
                    "What the version before had no place for isn't back yet: {why}. It is kept, and the next update tries again."
                );
                operation.notes.push(note(words, None, false));
                true
            }
        }
    }

    fn ask_for_left_out(&self, operation: &Operation, record: &Installation, kept: &Path) -> Result<Said, String> {
        let args = ["backup".into(), "return-left-out".into(), kept.into()];
        let run = self
            .server(record, &operation.to, &args)
            .map_err(|problem| problem.message)?;
        serde_json::from_str(&self.host.server(&run)?).map_err(|error| error.to_string())
    }
}

fn back_again(said: &Said) -> Option<String> {
    let kinds = said.kinds.join(", ");
    match said.returned {
        0 => None,
        1 => Some(format!("1 thing the version before had no place for is back: {kinds}.")),
        count => Some(format!(
            "{count} things the version before had no place for are back: {kinds}."
        )),
    }
}
