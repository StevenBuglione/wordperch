//! Study's types as Kotlin writes them: every field in a route's reply ([`Mode::Full`]), defaults left out on the
//! study stream's lines and in `reader_study.state` ([`Mode::Lean`]). Fields keep the order of Kotlin's constructors.

use serde_json::Value;
use wordperch_domain::intelligence::study::{
    Challenge, StudyBlock, StudyHistory, StudyPage, StudyRecord, StudyRequest, StudySource,
};

use crate::tasks::wire::{Mode, Obj, Wire, strings};

impl Wire for StudySource {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("chapter", self.chapter)
            .put("href", self.href.as_str())
            .put("start", self.start)
            .put("end", self.end)
            .put("quote", self.quote.as_str())
            .def("names", strings(&self.names), self.names.is_empty())
            .def("highlighted", self.highlighted, !self.highlighted)
            .done()
    }
}

impl Wire for StudyBlock {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("kind", self.kind.as_str())
            .put("sources", self.sources.clone())
            .def("text", self.text.as_str(), self.text.is_empty())
            .def("ai", self.ai, !self.ai)
            .done()
    }
}

impl Wire for Challenge {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("kind", self.kind.as_str())
            .put("prompt", self.prompt.as_str())
            .put("options", strings(&self.options))
            .put("correct", self.correct.clone())
            .put("source", self.source)
            .put("why", self.why.as_str())
            .def("ai", self.ai, !self.ai)
            .done()
    }
}

impl Wire for StudyRecord {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .def("complete", self.complete, self.complete == 0)
            .def("correct", self.correct, self.correct == 0)
            .def("attempts", self.attempts, self.attempts == 0)
            .def("weak", strings(&self.weak), self.weak.is_empty())
            .def("recent", strings(&self.recent), self.recent.is_empty())
            .def("pending", self.pending, self.pending == 0)
            .def("total", self.total, self.total == 0)
            .done()
    }
}

impl Wire for StudyPage {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("mode", self.mode.as_str())
            .opt("upTo", self.up_to)
            .opt("chapter", self.chapter)
            .list("sources", &self.sources, mode)
            .list("blocks", &self.blocks, mode)
            .list("questions", &self.questions, mode)
            .opt("session", self.session.as_deref())
            .def("results", self.results.clone(), self.results.is_empty())
            .def("record", self.record.wire(mode), self.record == StudyRecord::default())
            .def("preparing", self.preparing, !self.preparing)
            .def("cached", self.cached, !self.cached)
            .opt("message", self.message.as_deref())
            .opt("requested", self.requested)
            .opt("from", self.from)
            .opt("person", self.person.as_deref())
            .def("withheld", self.withheld, self.withheld == 0)
            .done()
    }
}

impl Wire for StudyHistory {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .def("record", self.record.wire(mode), self.record == StudyRecord::default())
            .nested("active", self.active.as_ref(), mode)
            .def("revision", self.revision, self.revision == 0)
            .opt("lastSession", self.last_session.as_deref())
            .done()
    }
}

impl Wire for StudyRequest {
    fn wire(&self, mode: Mode) -> Value {
        let defaults = StudyRequest::default();
        Obj::new(mode)
            .def("mode", self.mode.as_str(), self.mode == defaults.mode)
            .opt("chapter", self.chapter)
            .def("depth", self.depth.as_str(), self.depth == defaults.depth)
            .def("count", self.count, self.count == defaults.count)
            .opt("noteId", self.note_id.as_deref())
            .def("lens", self.lens.as_str(), self.lens == defaults.lens)
            .opt("session", self.session.as_deref())
            .def("index", self.index, self.index == 0)
            .def("picks", self.picks.clone(), self.picks.is_empty())
            .def("restart", self.restart, !self.restart)
            .opt("choice", self.choice.as_deref())
            .opt("operationId", self.operation_id.as_deref())
            .opt("compareTo", self.compare_to.as_deref())
            .def("resumeOnly", self.resume_only, !self.resume_only)
            .opt("from", self.from)
            .opt("person", self.person.as_deref())
            .done()
    }
}

/// One line of the study stream: the page with defaults left out, and a newline.
pub fn line(page: &StudyPage) -> String {
    let mut line = page.wire(Mode::Lean).to_string();
    line.push('\n');
    line
}
