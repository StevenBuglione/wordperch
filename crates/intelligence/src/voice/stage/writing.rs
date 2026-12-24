use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use wordperch_intelligence_api::voice::pictures::{Loaded, Loads, Sketches};
use wordperch_voice_api::{LiveTool, LiveTools, Unmet};

use super::draw::unmet;
use super::{Book, Stage, named, text, tools};

const MOST: usize = 3;
const TOOL: &str = "show";

#[derive(Debug, Default)]
struct Drawn {
    stage: Option<Stage>,
    names: Vec<String>,
}

pub(in crate::voice) struct Writing {
    loads: Loads,
    drawn: Mutex<Drawn>,
}

impl std::fmt::Debug for Writing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Writing")
    }
}

impl Writing {
    pub(in crate::voice) fn new(loads: Loads) -> Self {
        Self {
            loads,
            drawn: Mutex::default(),
        }
    }

    fn drawn(&self) -> std::sync::MutexGuard<'_, Drawn> {
        self.drawn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stage(&self) -> Stage {
        let book = (self.loads)().and_then(|Loaded { scope, title, ahead }| Book::new(scope, &title, ahead));
        Stage::new(book)
    }
}

impl LiveTools for Writing {
    fn offered(&self) -> Vec<LiveTool> {
        vec![tools::written()]
    }

    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet> {
        if name != TOOL {
            return Err(unmet("unknown_tool", "WordPerch doesn't have that tool."));
        }
        let id = named(&text(&tools::fields(arguments)?, "picture"))?;
        let mut drawn = self.drawn();
        let known = drawn.names.iter().position(|known| *known == id);
        if known.is_none() && drawn.names.len() >= MOST {
            return Err(unmet("too_many", "One answer can't hold any more pictures."));
        }
        drawn.stage.get_or_insert_with(|| self.stage()).call(TOOL, arguments)?;
        let at = known.unwrap_or_else(|| {
            drawn.names.push(id);
            drawn.names.len() - 1
        });
        Ok(format!(
            "It's ready. Write [p{}] once, on a line of its own, where it belongs in your answer.",
            at + 1
        ))
    }

    fn opened(&self, _chapter: i64) {}
}

impl Sketches for Writing {
    fn pictures(&self) -> Vec<Value> {
        let drawn = self.drawn();
        let kept = |id: &String| drawn.stage.as_ref()?.kept(id.strip_prefix("agent-")?);
        drawn.names.iter().filter_map(kept).collect()
    }
}
