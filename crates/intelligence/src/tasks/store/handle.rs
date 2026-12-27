use std::sync::{Mutex, Weak};

use tokio::sync::watch;
use wordperch_core::utf16;
use wordperch_providers_api::turns::{Limit, Used, short};
use wordperch_signals::event::Outcome;
use wordperch_signals::hub::{Forget, forget};
use wordperch_signals::turn::{Begun, Ended, Turn};

use super::{MAX_STEPS, Tasks, done, lock, now_ms, signalled, summary, write};
use crate::tasks::model::{
    Event, Queue, ReasoningSource, Sent, Status, Step, StepKind, Task, TaskProvider, ToolCall, ToolState,
};
use crate::tasks::problems::{BUDGET, BUSY, EMPTY, RETRYABLE, explained};

#[derive(Debug)]
struct State {
    task: Task,
    cancellable: bool,
    stopped_by: Option<String>,
    running: bool,
    spent: Option<Limit>,
}

fn ending(status: Status, problem: Option<&str>) -> Outcome {
    match status {
        Status::Failed if problem == Some(EMPTY) => Outcome::Blank,
        Status::Failed if problem == Some(BUDGET) => Outcome::OutOfTime,
        Status::Done => Outcome::Done,
        Status::Stopped => Outcome::Stopped,
        Status::Refused => Outcome::Refused,
        Status::Failed | Status::Queued | Status::Running => Outcome::Failed,
    }
}

#[derive(Debug)]
pub struct Handle {
    tasks: Weak<Tasks>,
    pub reader: Option<String>,
    state: Mutex<State>,
    stop: watch::Sender<bool>,
    pub signal: Turn,
}

impl Handle {
    pub(super) fn new(tasks: Weak<Tasks>, reader: Option<String>, task: Task, cancellable: bool) -> Self {
        let signal = Turn::begin(Begun {
            id: &task.id,
            reader: reader.as_deref(),
            task: signalled(task.kind),
            book: task.book.as_deref(),
            thread: task.thread.as_deref(),
        });
        Self {
            signal,
            tasks,
            reader,
            state: Mutex::new(State {
                task,
                cancellable,
                stopped_by: None,
                running: false,
                spent: None,
            }),
            stop: watch::channel(false).0,
        }
    }

    pub fn id(&self) -> String {
        lock(&self.state).task.id.clone()
    }

    pub fn task(&self) -> Task {
        lock(&self.state).task.clone()
    }

    pub fn stopped(&self) -> bool {
        lock(&self.state).stopped_by.is_some()
    }

    pub fn cancellable(&self) -> bool {
        lock(&self.state).cancellable
    }

    pub fn set_cancellable(&self, cancellable: bool) {
        lock(&self.state).cancellable = cancellable;
    }

    pub fn set_running(&self, running: bool) {
        lock(&self.state).running = running;
    }

    pub fn used(&self, used: Used) -> Option<ToolCall> {
        if let Some(limit) = used.spent {
            lock(&self.state).spent.get_or_insert(limit);
        }
        let shown = self.tool(used.call)?;
        let id = self.id();
        if let Some(card) = used.card
            && let Some(tasks) = self.tasks.upgrade()
            && let Some(trail) = lock(&tasks.trails).get(&id)
        {
            trail.card(card);
        }
        Some(shown)
    }

    pub(super) fn reason(&self, reason: &'static str) -> &'static str {
        let spent = lock(&self.state).spent.filter(|_| reason == EMPTY);
        let Some(limit) = spent else { return reason };
        self.signal.ending(match limit {
            Limit::Steps => Outcome::TooManySteps,
            Limit::Text => Outcome::TooMuchText,
        });
        BUDGET
    }

    pub fn stop_signal(&self) -> watch::Receiver<bool> {
        self.stop.subscribe()
    }

    fn publish(&self, event: Event) {
        if let Some(tasks) = self.tasks.upgrade() {
            tasks.publish(self.reader.clone(), event);
        }
    }

    fn now(&self) -> i64 {
        self.tasks.upgrade().map_or_else(now_ms, |t| t.now())
    }

    fn update(&self, change: impl FnOnce(&Task, i64) -> Option<Task>) -> Option<Task> {
        let now = self.now();
        let mut state = lock(&self.state);
        let mut next = change(&state.task, now)?;
        next.cancellable = !next.status.ended() && state.cancellable;
        next.error = None;
        next.refusal = None;
        let shown = explained(next);
        state.task = shown.clone();
        drop(state);
        if let Some(tasks) = self.tasks.upgrade() {
            drop(write(tasks.store(), &shown));
        }
        Some(shown)
    }

    pub fn step(&self, kind: StepKind, label: &str, count: Option<i32>) {
        let changed = self.update(|current, at| {
            if let Some(last) = current.steps.last()
                && last.kind == kind
                && last.label == label
                && last.ended_at.is_none()
            {
                return None;
            }
            let mut steps: Vec<Step> = current
                .steps
                .iter()
                .map(|s| if s.ended_at.is_none() { done(s, at) } else { s.clone() })
                .collect();
            steps.push(Step {
                kind,
                label: utf16::take(label, 120).into_owned(),
                at,
                ended_at: None,
                done_label: None,
                count,
            });
            let skip = steps.len().saturating_sub(MAX_STEPS);
            Some(Task {
                steps: steps.split_off(skip),
                ..current.clone()
            })
        });
        if let Some(task) = changed
            && let Some(step) = task.steps.last()
        {
            self.publish(Event::Step {
                id: task.id.clone(),
                step: step.clone(),
            });
        }
    }

    pub fn queued(&self, label: &str, queue: Queue) {
        if self.task().status.ended() {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                status: Status::Queued,
                queue: Some(queue),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
        self.step(StepKind::Waiting, label, None);
    }

    pub fn running(&self, kind: StepKind, label: &str, count: Option<i32>) {
        let status = self.task().status;
        if status != Status::Running
            && !status.ended()
            && let Some(task) = self.update(|t, _| {
                Some(Task {
                    status: Status::Running,
                    queue: None,
                    ..t.clone()
                })
            })
        {
            self.publish(Event::Changed(Box::new(task)));
        }
        self.step(kind, label, count);
    }

    pub fn sent(&self, sent: Sent) {
        let task = self.task();
        if task.sent.as_ref() == Some(&sent) || task.status.ended() {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                sent: Some(sent),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    pub fn book_title(&self, title: &str) {
        if self.task().book_title.as_deref() == Some(title) {
            return;
        }
        let kept = utf16::take(title, 200).into_owned();
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                book_title: Some(kept),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    pub fn provider(&self, provider: TaskProvider) {
        if self.task().provider.as_ref() == Some(&provider) {
            return;
        }
        if let Some(task) = self.update(|t, _| {
            Some(Task {
                provider: Some(provider),
                ..t.clone()
            })
        }) {
            self.publish(Event::Changed(Box::new(task)));
        }
    }

    pub fn text(&self, delta: &str) {
        let task = self.task();
        if delta.is_empty() || task.status.ended() {
            return;
        }
        self.signal.said(delta);
        if let Some(tasks) = self.tasks.upgrade() {
            let now = tasks.now();
            if let Some(trail) = lock(&tasks.trails).get(&task.id) {
                trail.answered(now);
            }
        }
        self.publish(Event::Text {
            id: task.id,
            delta: delta.to_owned(),
        });
    }

    pub fn reasoning(&self, delta: &str, summary: bool) {
        let task = self.task();
        if delta.is_empty() || task.status.ended() {
            return;
        }
        self.signal.thought(delta);
        let source = if summary {
            ReasoningSource::Summary
        } else {
            ReasoningSource::Raw
        };
        if let Some(tasks) = self.tasks.upgrade() {
            let now = tasks.now();
            if let Some(trail) = lock(&tasks.trails).get_or_insert(&task.id) {
                trail.thought(delta, source, now);
            }
        }
        self.publish(Event::Reasoning {
            id: task.id,
            delta: delta.to_owned(),
            source,
        });
    }

    pub fn tool(&self, call: ToolCall) -> Option<ToolCall> {
        let task = self.task();
        if task.status.ended() {
            return None;
        }
        if call.state == ToolState::Running {
            self.signal.used_tool();
        } else {
            self.signal.tool_ended();
        }
        let mut shown = short(call);
        if let Some(tasks) = self.tasks.upgrade() {
            let now = tasks.now();
            if let Some(trail) = lock(&tasks.trails).get_or_insert(&task.id) {
                shown = trail.call(shown, now);
            }
        }
        self.publish(Event::Tool {
            id: task.id,
            call: shown.clone(),
        });
        Some(shown)
    }

    fn hidden(&self, ended: &Task) {
        let (Some(reader), Some(book), Some(tasks)) = (&self.reader, &ended.book, self.tasks.upgrade()) else {
            return;
        };
        if ended.status == Status::Done || wordperch_signals::development(reader).is_none() {
            return;
        }
        let private = tasks.store().read(|db| crate::gate::privacy(db, reader, Some(book)));
        if private.is_ok_and(|(_, private)| private) {
            forget(Forget::Book {
                reader: reader.clone(),
                book: book.clone(),
            });
        }
    }

    pub fn cancel(&self, by: &str) -> bool {
        let running = {
            let mut state = lock(&self.state);
            if state.task.status.ended() || !state.cancellable {
                return false;
            }
            state.stopped_by = Some(by.to_owned());
            state.running
        };
        if running {
            self.stop.send_replace(true);
        } else {
            self.end(Status::Stopped, None);
        }
        true
    }

    pub fn end(&self, status: Status, problem: Option<&str>) {
        if !status.ended() {
            return;
        }
        let stopped_by = lock(&self.state).stopped_by.clone();
        let ended = self.update(|current, at| {
            if current.status.ended() {
                return None;
            }
            let problem = problem.map(|p| utf16::take(p, 80).into_owned());
            let retryable = (status == Status::Failed && problem.as_deref().is_some_and(|p| RETRYABLE.contains(&p)))
                || (status == Status::Refused && problem.as_deref().is_some_and(|p| BUSY.contains(&p)));
            let steps = current
                .steps
                .iter()
                .map(|s| match (s.ended_at, status) {
                    (Some(_), _) => s.clone(),
                    (None, Status::Done) => done(s, at),
                    (None, _) => Step {
                        ended_at: Some(at),
                        ..s.clone()
                    },
                })
                .collect();
            Some(Task {
                status,
                problem,
                finished_at: Some(at),
                cancellable: false,
                queue: None,
                stopped_by: (status == Status::Stopped).then(|| stopped_by.unwrap_or_else(|| "reader".into())),
                steps,
                retryable,
                summary: current.sent.as_ref().and_then(summary),
                ..current.clone()
            })
        });
        let Some(ended) = ended else {
            return;
        };
        let sent = ended.sent.as_ref();
        let count = |of: fn(&Sent) -> i32| sent.map(of).and_then(|n| u32::try_from(n).ok()).unwrap_or_default();
        self.signal.ended(Ended {
            provider: ended.provider.as_ref().map(|provider| provider.id.as_str()),
            model: ended.provider.as_ref().and_then(|provider| provider.model.as_deref()),
            outcome: ending(ended.status, ended.problem.as_deref()),
            problem: ended.problem.as_deref(),
            passages: count(|sent| sent.passages),
            notes: count(|sent| sent.notes),
        });
        self.hidden(&ended);
        if let Some(tasks) = self.tasks.upgrade() {
            let mut live = lock(&tasks.live);
            if live.get(&ended.id).is_some_and(|h| std::ptr::eq(h.as_ref(), self)) {
                live.remove(&ended.id);
            }
        }
        self.publish(Event::Changed(Box::new(ended)));
    }
}
