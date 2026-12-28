use std::sync::{Mutex, PoisonError};

use serde_json::json;
use wordperch_core::utf16;
use wordperch_voice_api::{FINISH, GO_ON, LiveTool, Unmet};

use super::{Board, refused};
use crate::voice::purpose::agrees;

const READS: &str = "Ends this conversation and reads the reader's book aloud from their place. Use it once, only when \
their latest words clearly agree to go on or ask for it.";
const ENDS: &str = "Ends this conversation quietly and leaves the reader in their book. Nothing is read aloud. Use it \
once, when they don't want to go on reading aloud, will read it themselves, or say goodbye.";
const OVER: &str = "The conversation is over. Say nothing more.";
const UNCLEAR: &str = "The reader hasn't clearly said so yet. Ask them plainly whether to go on reading now.";
const SPENT: &str = "Those words answered the question on their screen, so they don't end this conversation. Go on with \
it.";
const DECLINED: &str =
    "The reader doesn't want it read aloud. If they are done, use end_conversation. Otherwise stay and talk.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::voice) enum Leaving {
    Reading,
    Quietly,
}

#[derive(Debug, Default)]
pub(super) struct Going {
    doubted: Option<String>,
    spent: Option<u32>,
    leaving: Option<Leaving>,
}

pub(super) fn tools() -> [LiveTool; 2] {
    let tool = |name, title, description: &str| LiveTool {
        name,
        title,
        description: description.to_owned(),
        schema: json!({"type": "object", "properties": {}, "additionalProperties": false}).to_string(),
        changes: true,
    };
    [
        tool(GO_ON, "Went on reading", READS),
        tool(FINISH, "Ended the conversation", ENDS),
    ]
}

impl Board {
    pub(in crate::voice) fn purposeful(mut self, purposeful: bool) -> Self {
        self.going = purposeful.then(Mutex::default);
        self
    }

    pub(in crate::voice) fn leaving(&self) -> Option<Leaving> {
        let going = self.going.as_ref()?;
        going.lock().unwrap_or_else(PoisonError::into_inner).leaving
    }

    pub(in crate::voice) fn agrees(&self) -> bool {
        self.leave(GO_ON).is_ok()
    }

    pub(in crate::voice) fn spends(&self, turn: u32) {
        if let Some(going) = &self.going {
            going.lock().unwrap_or_else(PoisonError::into_inner).spent = Some(turn);
        }
    }

    fn latest(&self) -> (Option<u32>, String) {
        let words = self.words.borrow();
        let Some((turn, said)) = words.latest() else {
            return (None, String::new());
        };
        let last = said.lines().rfind(|line| !utf16::is_blank(line));
        (Some(turn), last.unwrap_or_default().to_owned())
    }

    pub(super) fn leave(&self, name: &str) -> Result<String, Unmet> {
        let Some(going) = &self.going else {
            return Err(refused("not_offered", "That can't be done in this conversation."));
        };
        let (turn, line) = self.latest();
        let mut going = going.lock().unwrap_or_else(PoisonError::into_inner);
        if turn.is_some() && turn == going.spent {
            return Err(refused("not_asked", SPENT));
        }
        let leaving = if name == GO_ON {
            going.reads(line).map(|()| Leaving::Reading)
        } else if line.is_empty() || line.contains('?') {
            Err(refused("not_asked", UNCLEAR))
        } else {
            Ok(Leaving::Quietly)
        };
        going.leaving = Some(leaving?);
        self.ready.notify_one();
        Ok(OVER.to_owned())
    }
}

impl Going {
    fn reads(&mut self, line: String) -> Result<(), Unmet> {
        let again = !line.contains('?') && self.doubted.as_ref().is_some_and(|before| *before != line);
        match agrees(&line) {
            Some(true) => Ok(()),
            Some(false) => Err(refused("declined", DECLINED)),
            None if again && !line.is_empty() => Ok(()),
            None => {
                self.doubted = (!line.is_empty()).then_some(line);
                Err(refused("not_asked", UNCLEAR))
            }
        }
    }
}
