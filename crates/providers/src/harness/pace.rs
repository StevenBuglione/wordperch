use tokio::time::Instant;
use wordperch_harness_api::Output;
use wordperch_signals::pace::Stage;
use wordperch_signals::{Trace, current};

pub(super) struct Pacing {
    trace: Option<Trace>,
    since: Instant,
    now: Option<Stage>,
}

fn shows_work(output: &Output) -> bool {
    matches!(
        output,
        Output::Answer { .. } | Output::Reasoning { .. } | Output::UsedTool(_)
    )
}

impl Pacing {
    pub(super) fn begin(since: Instant, asks: bool) -> Self {
        Self {
            trace: current().filter(|_| asks),
            since,
            now: Some(Stage::Program),
        }
    }

    fn passed(&mut self, stage: Stage, next: Option<Stage>) {
        let took = self.since.elapsed();
        self.since = Instant::now();
        self.now = next;
        if let Some(trace) = &self.trace {
            trace.took(stage, took);
        }
    }

    pub(super) fn heard(&mut self, asked: bool) {
        if self.now == Some(Stage::Program) {
            let next = if asked { Stage::Model } else { Stage::Session };
            self.passed(Stage::Program, Some(next));
        }
    }

    pub(super) fn answered(&mut self, asked: bool, outputs: &[Output]) {
        if self.now == Some(Stage::Session) && asked {
            self.passed(Stage::Session, Some(Stage::Model));
        }
        if self.now == Some(Stage::Model) && outputs.iter().any(shows_work) {
            self.passed(Stage::Model, None);
        }
    }
}
