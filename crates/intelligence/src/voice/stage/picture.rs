use serde_json::{Map, Value, json};

use super::book::Excerpt;

pub(super) const CATALOG: &str = "https://wordperch.app/a2ui/stage/1";
const VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Passage,
    Edge,
    Ties,
    Place,
    Count,
}

impl Kind {
    pub(super) const ALL: [Self; 5] = [Self::Passage, Self::Edge, Self::Ties, Self::Place, Self::Count];

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Passage => "Passage",
            Self::Edge => "Edge",
            Self::Ties => "Ties",
            Self::Place => "Place",
            Self::Count => "Count",
        }
    }

    pub(super) fn read(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name().eq_ignore_ascii_case(name))
    }

    pub(super) const fn props(self) -> &'static [&'static str] {
        match self {
            Self::Passage => &["heading", "text", "quote", "lifted", "lit", "echo", "echoFrom"],
            Self::Edge => &["title", "chapters", "people", "moments", "open", "left"],
            Self::Ties => &["title", "nodes", "links", "focus", "shape", "blanks", "lit"],
            Self::Place => &["line", "waters", "ways", "places", "people", "rise", "focus"],
            Self::Count => &[
                "line", "one", "many", "start", "every", "unit", "time", "end", "kept", "hidden", "control",
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Quoted,
    Known,
    Reading,
    WhatIf,
}

impl Source {
    const fn name(self) -> &'static str {
        match self {
            Self::Quoted => "quoted",
            Self::Known => "known",
            Self::Reading => "reading",
            Self::WhatIf => "whatif",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Picture {
    pub(super) kind: Kind,
    pub(super) source: Source,
    pub(super) plain: String,
    pub(super) quoted: Option<Excerpt>,
    pub(super) data: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cue {
    pub(super) answer: u32,
    pub(super) at: usize,
    pub(super) sound: usize,
}

impl Cue {
    pub(super) fn event(self, surface: &str, more: Value) -> Value {
        let mut event =
            json!({"type": "show", "answer": self.answer, "at": self.at, "sound": self.sound, "surface": surface});
        if let (Some(event), Value::Object(more)) = (event.as_object_mut(), more) {
            event.extend(more);
        }
        event
    }
}

impl Picture {
    fn root(&self) -> Value {
        let mut root = json!({"id": "root", "component": self.kind.name()});
        if let Some(root) = root.as_object_mut() {
            root.extend(
                self.kind
                    .props()
                    .iter()
                    .map(|key| ((*key).to_owned(), json!({"@path": format!("/{key}")}))),
            );
        }
        root
    }

    pub(super) fn event(&self, surface: &str, cue: Cue, from: Option<&str>) -> Value {
        let create = json!({"surfaceId": surface, "catalogId": CATALOG, "components": [self.root()],
            "dataModel": self.data});
        let mut more = json!({"source": self.source.name(), "plain": self.plain,
            "messages": [{"version": VERSION, "createSurface": create}]});
        if let Some(more) = more.as_object_mut() {
            if let Some(quoted) = &self.quoted {
                let chapter = quoted.numbered.then(|| ("chapter".to_owned(), quoted.chapter.into()));
                more.extend(chapter);
                more.insert("quote".to_owned(), quoted.mark.as_str().into());
                let place = json!({"href": quoted.href, "start": quoted.start, "end": quoted.end});
                more.insert("place".to_owned(), place);
            }
            if let Some(from) = from {
                more.insert("from".to_owned(), from.into());
            }
        }
        cue.event(surface, more)
    }
}
