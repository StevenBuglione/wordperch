use std::sync::Arc;

use crate::rules::ask::{
    ANSWER_LAYOUTS, AskAnswer, Brief, Draft as AskDraft, DraftMoment, Pending, Prose, STOPPED, UNANSWERED,
};
use crate::rules::words::WordDraft;
use rusqlite::Connection;
use wordperch_providers_api::Hosts;
use wordperch_providers_api::routes::{ACCOUNT_PREFIX, AccountRoute as _};
use wordperch_store::{Error, Result, Sqlite};

use crate::gate::{self, Gated};
use crate::preferences;
use wordperch_intelligence_api::assistant::models::{Chat, Filled, Form, TIDY};

use crate::tasks::model::TaskProvider;
use wordperch_providers_api::task::{AnswerForm, Draft, TaskRequest, TaskResult, Turn};

pub const UNAVAILABLE: &str = "local_provider_unavailable";

fn offered_as(task: &str) -> &str {
    if task == TIDY { "ask" } else { task }
}

const TASKS: [&str; 10] = [
    "explain",
    "ask",
    "recap",
    "quiz",
    "xray",
    "word",
    "study_prompt",
    "chapter_summary",
    "conversation",
    TIDY,
];

pub struct Choice<P: Hosts<Sqlite>> {
    pub route: Arc<P::AccountRoute>,
    pub gate: gate::Choice,
    pub requested: Option<String>,
}

impl<P: Hosts<Sqlite>> Clone for Choice<P> {
    fn clone(&self) -> Self {
        Self {
            route: Arc::clone(&self.route),
            gate: self.gate.clone(),
            requested: self.requested.clone(),
        }
    }
}

impl<P: Hosts<Sqlite>> std::fmt::Debug for Choice<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Choice")
            .field("route", &self.route)
            .field("gate", &self.gate)
            .field("requested", &self.requested)
            .finish()
    }
}

impl<P: Hosts<Sqlite>> Choice<P> {
    pub fn model(&self) -> &str {
        &self.gate.model
    }

    #[must_use]
    pub fn picking(self, reader: &str, picked: Option<&str>) -> Self {
        let route = &self.route;
        let Some(picked) = picked.filter(|p| {
            route.chooses_model()
                && *p != route.model()
                && wordperch_core::utf16::utf16_len(p) <= 200
                && route.accepts(reader, p)
        }) else {
            return self;
        };
        let mut gate = self.gate.clone();
        picked.clone_into(&mut gate.model);
        gate.route = route.gate(reader, picked);
        Self {
            gate,
            requested: Some(picked.to_owned()),
            ..self
        }
    }

    pub fn prose(&self) -> bool {
        self.route
            .declaration()
            .tasks
            .iter()
            .any(|c| c.task == "ask" && c.prose)
    }

    pub fn provider(&self) -> TaskProvider {
        self.gate.route.provider.clone()
    }

    pub fn profile(&self) -> String {
        self.route.choice_id()
    }
}

pub fn resolve<P: Hosts<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: Option<&str>,
    task: &str,
    requested: Option<&str>,
    routes: &[Arc<P::AccountRoute>],
) -> Result<Option<Choice<P>>> {
    let stored = preferences::read(db, reader)?;
    let selection = stored.settings.tasks.get(task).and_then(|v| v.as_str());
    let id = requested.or(selection).unwrap_or(&stored.settings.default_model);
    if id == "source" {
        return Ok(None);
    }
    if !TASKS.contains(&task) {
        return Err(Error::Failure("invalid_question"));
    }
    if id.starts_with(ACCOUNT_PREFIX) {
        let route = routes
            .iter()
            .find(|r| r.choice_id() == id)
            .ok_or(Error::Failure("intelligence_account_required"))?;
        if !route.tasks().iter().any(|t| t == offered_as(task)) {
            return Err(Error::Failure("provider_task_unsupported"));
        }
        let (revision, private) = gate::privacy(db, reader, book)?;
        if private {
            return Err(Error::Failure("intelligence_book_private"));
        }
        return Ok(Some(Choice {
            gate: gate::Choice {
                route: route.gate(reader, route.model()),
                model: route.model().to_owned(),
                preferences: stored.revision,
                book: revision,
                task: task.to_owned(),
            },
            route: Arc::clone(route),
            requested: None,
        }));
    }
    if requested.is_some_and(|r| r != "auto") {
        return Err(Error::Failure("provider_grant_required"));
    }
    Ok(None)
}

pub fn recheck<P: Hosts<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: Option<&str>,
    choice: Option<&Choice<P>>,
) -> Result<()> {
    match choice {
        Some(choice) => gate::check(db, reader, book, &choice.gate),
        None => Ok(()),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Runner<'a> {
    pub gated: Gated<'a>,
    pub reader: &'a str,
    pub book: Option<&'a str>,
}

struct Job<'a, P: Hosts<Sqlite>> {
    choice: &'a Choice<P>,
    task: &'a str,
    operation: Option<&'a str>,
}

impl Runner<'_> {
    async fn run<C: crate::Config, P: Hosts<Sqlite>>(
        &self,
        job: Job<'_, P>,
        title: String,
        mut request: TaskRequest,
        stream: bool,
    ) -> Result<TaskResult> {
        let Job {
            choice,
            task,
            operation,
        } = job;
        request.model.clone_from(&choice.requested);
        let call = gate::Call {
            reader: self.reader.to_owned(),
            book: self.book.map(str::to_owned),
            task: task.to_owned(),
            choice: choice.gate.clone(),
            operation: operation.map(str::to_owned),
            title: Some(title),
            compares: None,
            study: None,
        };
        gate::run_task::<C>(&self.gated, choice.route.as_ref(), call, request, stream).await
    }

    pub async fn answer<C: crate::Config, P: Hosts<Sqlite>>(
        &self,
        choice: &Choice<P>,
        task: &str,
        brief: &Brief,
        subject: Option<&str>,
        operation: Option<&str>,
    ) -> Result<AskDraft> {
        let earlier = brief.previous.iter().map(|text| Turn {
            by_reader: true,
            model: None,
            text: text.clone(),
        });
        let request = TaskRequest {
            question: Some(brief.question.clone()),
            about: brief.about.clone(),
            known: brief.known.clone(),
            earlier: earlier.collect(),
            subject: subject.map(str::to_owned),
            ..TaskRequest::new(
                self.reader,
                if subject.is_none() { "ask" } else { "xray" },
                brief.excerpts.clone(),
            )
        };
        let title = subject.unwrap_or(&brief.question).to_owned();
        let result = self
            .run::<C, P>(
                Job {
                    choice,
                    task,
                    operation,
                },
                title,
                request,
                false,
            )
            .await?;
        match result.draft {
            Draft::Answer {
                title,
                subtitle,
                facts,
                because,
                citations,
                follow_ups,
                form,
            } => Ok(AskDraft {
                title,
                subtitle,
                facts,
                because,
                moments: moments(citations),
                follow_ups,
                open_ui: form
                    .and_then(|f| ANSWER_LAYOUTS.get(layout(f)))
                    .map(|l| (*l).to_owned()),
            }),
            Draft::Entity {
                name,
                role,
                description,
                facts,
                citations,
            } => Ok(AskDraft {
                title: name,
                subtitle: role,
                facts,
                because: description,
                moments: moments(citations),
                follow_ups: Vec::new(),
                open_ui: None,
            }),
            Draft::Explanation { .. }
            | Draft::Question { .. }
            | Draft::Summary { .. }
            | Draft::Definition { .. }
            | Draft::StudySet(_)
            | Draft::Data(_)
            | Draft::Prose { .. } => Err(Error::Failure(UNAVAILABLE)),
        }
    }

    pub async fn chat<C: crate::Config, P: Hosts<Sqlite>>(
        &self,
        choice: &Choice<P>,
        chat: Chat,
        operation: Option<&str>,
    ) -> Result<Prose> {
        let request = TaskRequest {
            question: Some(chat.question),
            earlier: chat.history.turns,
            left_out: chat.history.left_out,
            about: chat.about,
            known: chat.known,
            prose: true,
            aloud: chat.aloud,
            drawing: chat.drawing,
            ..TaskRequest::new(self.reader, "ask", chat.passages)
        };
        self.written::<C, P>(choice, chat.title, request, operation).await
    }

    async fn written<C: crate::Config, P: Hosts<Sqlite>>(
        &self,
        choice: &Choice<P>,
        title: String,
        request: TaskRequest,
        operation: Option<&str>,
    ) -> Result<Prose> {
        let job = Job {
            choice,
            task: "ask",
            operation,
        };
        match self.run::<C, P>(job, title, request, true).await {
            Ok(TaskResult {
                draft: Draft::Prose { text, reasoning },
                ..
            }) => Ok(Prose { text, reasoning }),
            Ok(_) | Err(Error::Failure("openrouter_failed")) => Err(Error::Failure(UNANSWERED)),
            Err(other) => Err(other),
        }
    }

    pub async fn fill<C: crate::Config, P: Hosts<Sqlite>>(&self, choice: &Choice<P>, form: Form) -> Result<Filled> {
        let request = TaskRequest {
            written: Some(form.written),
            ..TaskRequest::new(self.reader, offered_as(form.task), form.passages)
        };
        let job = Job {
            choice,
            task: form.task,
            operation: Some(&form.operation),
        };
        let TaskResult { draft, usage } = self.run::<C, P>(job, form.title, request, false).await?;
        match draft {
            Draft::Data(answer) => Ok(Filled { answer, usage }),
            Draft::Explanation { .. }
            | Draft::Question { .. }
            | Draft::Summary { .. }
            | Draft::Answer { .. }
            | Draft::Entity { .. }
            | Draft::Definition { .. }
            | Draft::StudySet(_)
            | Draft::Prose { .. } => Err(Error::Failure(UNAVAILABLE)),
        }
    }

    pub async fn word<C: crate::Config, P: Hosts<Sqlite>>(
        &self,
        choice: &Choice<P>,
        word: &str,
        sentence: &str,
        language: Option<&str>,
        operation: Option<&str>,
    ) -> Result<WordDraft> {
        let request = TaskRequest {
            word: Some(word.to_owned()),
            translate_to: language.map(str::to_owned),
            ..TaskRequest::new(self.reader, "word", vec![sentence.to_owned()])
        };
        let title = if language.is_some() {
            format!("Translate “{word}”")
        } else {
            format!("Define “{word}”")
        };
        let result = self
            .run::<C, P>(
                Job {
                    choice,
                    task: "word",
                    operation,
                },
                title,
                request,
                false,
            )
            .await?;
        match result.draft {
            Draft::Definition {
                part_of_speech,
                definition,
                translation,
                sentence,
            } => Ok(WordDraft {
                part_of_speech,
                definition,
                translation,
                sentence,
            }),
            Draft::Explanation { .. }
            | Draft::Question { .. }
            | Draft::Summary { .. }
            | Draft::Answer { .. }
            | Draft::Entity { .. }
            | Draft::StudySet(_)
            | Draft::Data(_)
            | Draft::Prose { .. } => Err(Error::Failure(UNAVAILABLE)),
        }
    }
}

fn moments(citations: Vec<wordperch_providers_api::task::Citation>) -> Vec<DraftMoment> {
    citations
        .into_iter()
        .filter_map(|c| {
            Some(DraftMoment {
                excerpt: i32::try_from(c.passage).ok()?,
                label: c.label,
            })
        })
        .collect()
}

const fn layout(form: AnswerForm) -> usize {
    match form {
        AnswerForm::SummarySources => 0,
        AnswerForm::TrailSummary => 1,
        AnswerForm::Recall => 2,
        AnswerForm::Compare => 3,
        AnswerForm::TrailPractice => 4,
        AnswerForm::SourcesPractice => 5,
    }
}

pub fn finish(pending: Pending, drafted: Result<AskDraft>, strict: bool) -> Result<AskAnswer> {
    let draft = match drafted {
        Ok(draft) => Some(draft),
        Err(Error::Failure(STOPPED)) => return Err(Error::Failure(STOPPED)),
        Err(Error::Failure("openrouter_failed")) if strict => return Err(Error::Failure(UNANSWERED)),
        Err(failure) if strict => return Err(failure),
        Err(_) => None,
    };
    pending
        .finish(Ok(draft), strict, wordperch_openui::answer)
        .map_err(|_| Error::Failure(UNANSWERED))
}

pub fn prose(pending: Pending, written: Result<Prose>) -> Result<AskAnswer> {
    pending.prose(Ok(written?)).map_err(|_| Error::Failure(UNANSWERED))
}

pub fn looked_up(
    phase: impl FnOnce(std::result::Result<WordDraft, String>) -> std::result::Result<(), String>,
    reply: Result<WordDraft>,
) -> Result<()> {
    match reply {
        Ok(draft) => phase(Ok(draft)).map_err(|_| Error::Failure(UNANSWERED)),
        Err(Error::Failure(code)) => phase(Err(code.to_owned())).map_err(|_| Error::Failure(code)),
        Err(other) => Err(other),
    }
}
