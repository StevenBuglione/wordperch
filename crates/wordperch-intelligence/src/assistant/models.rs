//! A reader's own AI account answering Ask, Explain, Word and X-Ray (Kotlin `Intelligence.resolve`'s account side,
//! `LocalChoice`, `Library.modelChoice`, `writer`, `proseWriter`, `wordForReader`'s model and `ContractTasks.answer`,
//! `prose` and `word`). Every call goes through the gate ([`gate::run_task`]) as one AI task, or within the task a
//! conversation's answer runs. This server runs no model of its own here: only the account the reader chose answers,
//! and nothing falls back from an account to another route.

use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::ask::{
    ANSWER_LAYOUTS, AskAnswer, Brief, Draft as AskDraft, DraftMoment, Pending, Prose, STOPPED, UNANSWERED,
};
use wordperch_domain::intelligence::words::WordDraft;

use crate::gate::{self, Gated};
use crate::preferences;
use crate::providers::routes::AccountRoute;
use crate::providers::task::{AnswerForm, Draft, TaskRequest, TaskResult};
use crate::tasks::model::TaskProvider;
use crate::threads::ACCOUNT_PREFIX;

/// A provider's "cannot run now", as Kotlin's callers name it (`unavailable`).
pub const UNAVAILABLE: &str = "local_provider_unavailable";

/// The tasks a reader picks a model for (`IntelligenceTask`).
const TASKS: [&str; 9] = [
    "explain",
    "ask",
    "recap",
    "quiz",
    "xray",
    "word",
    "study_prompt",
    "chapter_summary",
    "conversation",
];

/// Where one task runs (`LocalChoice` with an account): the reader's route, the gate's choice, and the model the
/// reader picked for this answer in the chat (#241), if the account lets them.
#[derive(Debug, Clone)]
pub struct Choice {
    pub route: Arc<AccountRoute>,
    pub gate: gate::Choice,
    pub requested: Option<String>,
}

impl Choice {
    /// The model shown on the receipt and the result.
    pub fn model(&self) -> &str {
        &self.gate.model
    }

    /// `picking`: this choice with `picked` as its model, when the account lets `reader` pick that one; otherwise as
    /// it is, on the account's own model.
    #[must_use]
    pub fn picking(self, reader: &str, picked: Option<&str>) -> Self {
        let route = &self.route;
        let Some(picked) = picked.filter(|p| {
            route.chooses_model
                && *p != route.model
                && wordperch_domain::kotlin::utf16_len(p) <= 200
                && route.accepts(reader, p)
        }) else {
            return self;
        };
        let mut gate = self.gate.clone();
        picked.clone_into(&mut gate.model);
        gate.route = route.gate(picked);
        Self {
            gate,
            requested: Some(picked.to_owned()),
            ..self
        }
    }

    /// Whether the account answers Ask in prose (#215).
    pub fn prose(&self) -> bool {
        self.route
            .declaration()
            .tasks
            .iter()
            .any(|c| c.task == "ask" && c.prose)
    }

    /// Who answers, as Activity shows it (`AiTaskProviders.of(choice)`).
    pub fn provider(&self) -> TaskProvider {
        self.route.provider(self.model())
    }

    /// What a sealed offer is bound to: the account's choice (`profile`).
    pub fn profile(&self) -> String {
        self.route.choice_id()
    }
}

/// `Intelligence.resolve` where this server runs no model: the reader's account for `task` on `book`, `None` for
/// none (the book's own answer), or the refusal. `requested` is the choice the request names; otherwise the reader's
/// setting for the task applies. `routes` are the accounts readers may use now.
pub fn resolve(
    db: &Connection,
    reader: &str,
    book: &str,
    task: &str,
    requested: Option<&str>,
    routes: &[Arc<AccountRoute>],
) -> Result<Option<Choice>> {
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
        if !route.tasks().iter().any(|t| t == task) {
            return Err(Error::Failure("provider_grant_required"));
        }
        let (revision, private) = gate::privacy(db, reader, book)?;
        if private {
            return Err(Error::Failure("intelligence_book_private"));
        }
        return Ok(Some(Choice {
            gate: gate::Choice {
                route: route.gate(&route.model),
                model: route.model.clone(),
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

/// `requireChoice`'s check of a choice, again: the reader's settings and the book's privacy as they were.
pub fn recheck(db: &Connection, reader: &str, book: &str, choice: Option<&Choice>) -> Result<()> {
    match choice {
        Some(choice) => gate::check(db, reader, book, &choice.gate),
        None => Ok(()),
    }
}

/// One model call for a reader about a book, through the gate.
#[derive(Debug, Clone, Copy)]
pub struct Runner<'a> {
    pub gated: Gated<'a>,
    pub reader: &'a str,
    pub book: &'a str,
}

impl Runner<'_> {
    /// `runLocal(grant, book, task, choice, evidence, operation, title = title)`, its request on the picked model.
    async fn run(
        &self,
        choice: &Choice,
        task: &str,
        operation: Option<&str>,
        title: String,
        mut request: TaskRequest,
        stream: bool,
    ) -> Result<TaskResult> {
        request.model.clone_from(&choice.requested);
        let call = gate::Call {
            reader: self.reader.to_owned(),
            book: self.book.to_owned(),
            task: task.to_owned(),
            choice: choice.gate.clone(),
            operation: operation.map(str::to_owned),
            title: Some(title),
            compares: None,
            study: None,
        };
        gate::run_task(&self.gated, choice.route.as_ref(), call, request, stream).await
    }

    /// `writer` and `ContractTasks.answer`: Ask (or X-Ray, with `subject`) over the brief's excerpts, as Ask's draft.
    /// `task` is the capability (`ask`, `explain` or `xray`); an explanation of a note sends only its first excerpt.
    pub async fn answer(
        &self,
        choice: &Choice,
        task: &str,
        brief: &Brief,
        subject: Option<&str>,
        operation: Option<&str>,
    ) -> Result<AskDraft> {
        let excerpts = if task == "explain" {
            brief.excerpts.iter().take(1).cloned().collect()
        } else {
            brief.excerpts.clone()
        };
        let request = TaskRequest {
            question: Some(brief.question.clone()),
            previous: brief.previous.clone(),
            subject: subject.map(str::to_owned),
            ..TaskRequest::new(self.reader, if subject.is_none() { "ask" } else { "xray" }, excerpts)
        };
        let title = subject.unwrap_or(&brief.question).to_owned();
        let result = self.run(choice, task, operation, title, request, false).await?;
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
                open_ui: form.map(|f| ANSWER_LAYOUTS[layout(f)].to_owned()),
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
            _ => Err(Error::Failure(UNAVAILABLE)),
        }
    }

    /// `proseWriter` and `ContractTasks.prose`: a conversation's answer in the model's own words, streamed onto its
    /// task. A reply that isn't prose, or that OpenRouter's check found ungrounded, is no answer.
    pub async fn prose(&self, choice: &Choice, brief: &Brief, operation: Option<&str>) -> Result<Prose> {
        let request = TaskRequest {
            question: Some(brief.question.clone()),
            previous: brief.previous.clone(),
            prose: true,
            ..TaskRequest::new(self.reader, "ask", brief.excerpts.clone())
        };
        let ran = self
            .run(choice, "ask", operation, brief.question.clone(), request, true)
            .await;
        match ran {
            Ok(TaskResult {
                draft: Draft::Prose { text, reasoning },
                ..
            }) => Ok(Prose { text, reasoning }),
            Ok(_) | Err(Error::Failure("openrouter_failed")) => Err(Error::Failure(UNANSWERED)),
            Err(other) => Err(other),
        }
    }

    /// `ContractTasks.word`: `word` as it is used in `sentence`, or its translation into `language`.
    pub async fn word(
        &self,
        choice: &Choice,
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
        let result = self.run(choice, "word", operation, title, request, false).await?;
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
            _ => Err(Error::Failure(UNAVAILABLE)),
        }
    }
}

fn moments(citations: Vec<crate::providers::task::Citation>) -> Vec<DraftMoment> {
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

/// `AnswerForm.ordinal`.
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

/// `composeAnswer` once the model was asked: its draft checked against the passages, or the answer without it. A
/// conversation's answer (`strict`) fails rather than fall back: with the model's own failure, or [`UNANSWERED`] when
/// it wrote nothing the passages back up. Stop ends any answer.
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

/// `answerInProse` once the model answered in its own words.
pub fn prose(pending: Pending, written: Result<Prose>) -> Result<AskAnswer> {
    pending.prose(Ok(written?)).map_err(|_| Error::Failure(UNANSWERED))
}

/// A word lookup's phase ended by `failure`: a reason on the lookup, or the end of the request (`RETHROWN`), the
/// failure itself. Anything but a reader's failure ends it too.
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
