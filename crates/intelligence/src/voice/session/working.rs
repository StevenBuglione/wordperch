use wordperch_harness_api::WorkState;
use wordperch_voice_api::LiveTools as _;

use super::helper::Helper;
use super::{Live, StepKind, Wire};

impl Live<'_> {
    pub(super) async fn show(&mut self, socket: &impl Wire) {
        for frame in self.board.take() {
            self.saver.showed(&frame);
            let kind = frame.get("type").and_then(|kind| kind.as_str());
            let work = matches!(kind, Some("thinking" | "step"));
            let state = frame.pointer("/call/state").and_then(|state| state.as_str());
            if kind == Some("thinking") {
                self.task.signal.thinks();
            } else if work && state == Some("running") {
                self.task.signal.used_tool();
            }
            if self.thinks || !work {
                socket.text(&frame).await;
            }
        }
    }

    pub(super) fn spend(&mut self, spent: &wordperch_harness_api::Usage) {
        let add = |sum: &mut Option<i64>, units: Option<u64>| {
            if let Some(units) = units.and_then(|units| i64::try_from(units).ok()) {
                *sum = Some(sum.unwrap_or_default().saturating_add(units));
            }
        };
        add(&mut self.usage.input_units, spent.input_units);
        add(&mut self.usage.output_units, spent.output_units);
    }

    pub(super) fn wants(&mut self, answer: u32) -> bool {
        let wanted = self.answers.wanted(answer);
        if wanted && self.board.replies(answer) {
            self.moved_on();
            self.board.moved_on();
        }
        wanted
    }

    pub(super) fn moved_on(&mut self) {
        if self.helper.as_mut().is_some_and(Helper::stop) {
            self.board.worked(WorkState::Stopped);
            self.saver.works(WorkState::Stopped);
        }
    }

    pub(super) async fn thought(&mut self, socket: &impl Wire, text: &str, last: bool) {
        if self.thinks || self.saver.saves() {
            let clean = self.thinking.heard(text, last);
            if let Some(why) = self.thinking.held_back() {
                self.task.signal.held_back(why);
            }
            self.board.thought(&clean, self.thinking.summary());
            self.show(socket).await;
        }
    }

    pub(super) async fn worked(&mut self, socket: &impl Wire, state: WorkState) -> Option<&'static str> {
        if state == WorkState::Started {
            self.task.step(StepKind::Reading, "Looking it up", None);
        }
        self.works(socket, state).await
    }

    pub(super) async fn works(&mut self, socket: &impl Wire, state: WorkState) -> Option<&'static str> {
        match state {
            WorkState::Started => self.thinking.begins(),
            WorkState::Finished => self.thought(socket, "", true).await,
            WorkState::Stopped | WorkState::Failed => self.show(socket).await,
        }
        self.saver.works(state);
        self.board.worked(state);
        self.show(socket).await;
        self.board.spent().then_some("turn_limit")
    }
}
