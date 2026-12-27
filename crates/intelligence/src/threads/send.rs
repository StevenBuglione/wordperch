use std::sync::Arc;
use std::time::Duration;

use rusqlite::OptionalExtension as _;
use tokio::sync::watch;
use wordperch_core::utf16;
use wordperch_store::{Error, Result};

use super::{
    ANSWERED, AccountsOf, Answer, Answerer, Outgoing, Question, RETRYABLE, SharedAccounts, Threads, UNTITLED, Writing,
    choice_text, clean_title, insert, lock, messages, usable, uuid_shaped,
};
use crate::rules::spaces::without_note_words;
use crate::spaces;
use crate::tasks::model::Event;
use crate::tasks::model::{Context, Message, Part, Role, SendResult, Status, Thread};
use crate::tasks::problems::{STOPPED, words};
use crate::tasks::store::Link;

const WIND_DOWN: Duration = Duration::from_secs(1);
const LONGEST: usize = wordperch_intelligence_api::rules::history::LONGEST;

#[derive(Clone, Copy)]
struct Sending<'a> {
    reader: &'a str,
    id: &'a str,
    operation: &'a str,
}

impl Threads {
    pub fn send(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        input: &Outgoing,
        shared: &SharedAccounts,
        answer: Answerer,
    ) -> Result<SendResult> {
        let accounts: AccountsOf<'_> = shared.as_ref();
        let question = question_of(input)?;
        let (before, mut earlier, gone) = self.tasks.store().read(|db| {
            let before = self.thread(db, reader, id, accounts)?;
            Ok::<_, Error>((before, messages(db, id)?, spaces::kept_out(db, id)?))
        })?;
        if let Some(saved) = earlier.iter().find(|m| m.id == input.operation_id) {
            return Ok(SendResult {
                message: saved.clone(),
                thread: before,
                task: input.operation_id.clone(),
            });
        }
        if !ANSWERED.contains(&before.mode.as_str()) {
            return Err(Error::Failure("ai_thread_mode_unsupported"));
        }
        if input.context.len() > 8 {
            return Err(Error::Failure("invalid_question"));
        }
        let message = Message {
            id: input.operation_id.clone(),
            thread: id.to_owned(),
            role: Role::Reader,
            parts: vec![Part::Text { text: question.clone() }],
            context: input.context.clone(),
            task: None,
            provider: None,
            sent: None,
            elapsed_ms: None,
            scope: None,
            created_at: self.tasks.now(),
        };
        let choice = usable(input.choice.as_ref())?
            .or_else(|| before.choice.clone())
            .ok_or(Error::Failure("ai_model_required"))?;
        let stop = self.claim(id, &input.operation_id)?;
        let first = earlier.is_empty();
        let saved = self.tasks.store().write(|tx| {
            insert(tx, reader, &message)?;
            tx.execute(
                "UPDATE ai_thread SET updated_at=?, choice=?, title=CASE WHEN ? AND title=? THEN ? ELSE title END WHERE id=?",
                rusqlite::params![
                    message.created_at,
                    choice_text(&choice),
                    first,
                    UNTITLED,
                    clean_title(&question).ok(),
                    id
                ],
            )?;
            Ok::<_, Error>(())
        });
        if let Err(failed) = saved {
            lock(&self.writing).remove(id);
            return Err(failed);
        }
        let thread = self.tasks.store().read(|db| self.thread(db, reader, id, accounts))?;
        self.tasks.announce(reader, Event::Message(Box::new(message.clone())));
        self.tasks.announce(reader, Event::Thread(Box::new(thread.clone())));
        earlier.retain(|message| !gone.contains(&message.id));
        let asked = Question {
            thread: Thread {
                choice: Some(choice.clone()),
                ..before
            },
            message: message.clone(),
            earlier,
            choice,
            operation: input.operation_id.clone(),
            link: Link {
                thread: id.to_owned(),
                message: message.id.clone(),
            },
        };
        self.spawn_answer(reader, id, asked, &stop, (Arc::clone(shared), answer));
        Ok(SendResult {
            message,
            thread,
            task: input.operation_id.clone(),
        })
    }

    fn claim(&self, id: &str, task: &str) -> Result<watch::Sender<bool>> {
        let mut writing = lock(&self.writing);
        if writing.contains_key(id) {
            return Err(Error::Failure("ai_thread_busy"));
        }
        let stop = watch::channel(false).0;
        writing.insert(
            id.to_owned(),
            Writing {
                task: task.to_owned(),
                stop: stop.clone(),
            },
        );
        Ok(stop)
    }

    fn spawn_answer(
        self: &Arc<Self>,
        reader: &str,
        id: &str,
        asked: Question,
        stop: &watch::Sender<bool>,
        (accounts, answer): (SharedAccounts, Answerer),
    ) {
        let (threads, reader, id) = (Arc::clone(self), reader.to_owned(), id.to_owned());
        let mut stopped = stop.subscribe();
        let operation = asked.operation.clone();
        let started = std::time::Instant::now();
        tokio::spawn(wordperch_signals::trace::carry(async move {
            let mut writing = answer(asked);
            let written = tokio::select! {
                biased;
                _ = stopped.wait_for(|s| *s) => None,
                reply = &mut writing => Some(reply),
            };
            let reply = if let Some(reply) = written {
                reply
            } else {
                threads.wind_down(&operation, &mut writing).await;
                Err(Error::Failure(STOPPED))
            };
            drop(writing);
            let reply = reply.unwrap_or_else(|failure| problem_answer(&failure));
            let elapsed = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
            let finish = Arc::clone(&threads);
            drop(
                tokio::task::spawn_blocking(move || {
                    finish.finish(
                        Sending {
                            reader: &reader,
                            id: &id,
                            operation: &operation,
                        },
                        reply,
                        elapsed,
                        &accounts,
                    );
                })
                .await,
            );
        }));
    }

    async fn wind_down(&self, operation: &str, writing: &mut (impl Future<Output = Result<Answer>> + Send + Unpin)) {
        let Some(handle) = self.tasks.running(operation) else {
            return;
        };
        handle.cancel("reader");
        drop(tokio::time::timeout(WIND_DOWN, writing).await);
        handle.end(Status::Stopped, None);
    }

    fn finish(&self, sending: Sending<'_>, reply: Answer, elapsed: i64, accounts: &SharedAccounts) {
        let Sending { reader, id, operation } = sending;
        let task = self.tasks.get(reader, operation).ok().flatten();
        let cards = self.tasks.cards(operation);
        let mut parts = self.tasks.trail(operation);
        let said = reply.parts.iter().any(|part| matches!(part, Part::Text { .. }));
        let line = reply.line.clone().or_else(|| {
            reply.parts.iter().find_map(|p| match p {
                Part::Text { text } => Some(text.clone()),
                Part::Problem { message, .. } => Some(message.clone()),
                Part::Citation { .. }
                | Part::OpenUi { .. }
                | Part::Action { .. }
                | Part::FollowUps { .. }
                | Part::Card { .. }
                | Part::Reasoning { .. }
                | Part::ToolCall(_) => None,
            })
        });
        parts.extend(reply.parts);
        parts.extend(cards.into_iter().filter(|_| said));
        let mut answer = Message {
            id: wordperch_store::uuid().unwrap_or_else(|_| operation.to_owned()),
            thread: id.to_owned(),
            role: Role::Assistant,
            parts,
            context: reply.drew_on.into_iter().map(Context::notes_on).collect(),
            task: task.as_ref().map(|t| t.id.clone()),
            provider: task.as_ref().and_then(|t| t.provider.clone()),
            sent: task.as_ref().and_then(|t| t.sent.clone()),
            elapsed_ms: Some(elapsed),
            scope: reply.scope,
            created_at: self.tasks.now(),
        };
        let first_line =
            line.map(|l| utf16::take(utf16::lines(&l).first().copied().unwrap_or_default(), 160).into_owned());
        let saved = self.tasks.store().write(|tx| {
            let exists = tx
                .query_row("SELECT 1 FROM ai_thread WHERE id=?", [id], |_| Ok(()))
                .optional()?
                .is_some();
            if exists {
                let mut kept = answer.clone();
                without_note_words(&mut kept.parts);
                insert(tx, reader, &kept)?;
                spaces::copy_places(tx, operation, &answer.id)?;
                spaces::raise(tx, &answer.id, &reply.depends)?;
                spaces::name_sources(tx, reader, None, std::slice::from_mut(&mut answer))?;
                tx.execute(
                    "UPDATE ai_thread SET updated_at=?, last_line=? WHERE id=?",
                    rusqlite::params![answer.created_at, first_line, id],
                )?;
            }
            Ok::<_, Error>(exists)
        });
        lock(&self.writing).remove(id);
        if !matches!(saved, Ok(true)) {
            return;
        }
        self.tasks.announce(reader, Event::Message(Box::new(answer)));
        if let Ok(thread) = self
            .tasks
            .store()
            .read(|db| self.thread(db, reader, id, accounts.as_ref()))
        {
            self.tasks.announce(reader, Event::Thread(Box::new(thread)));
        }
    }
}

fn problem_answer(failure: &Error) -> Answer {
    let (code, retryable) = match failure {
        Error::Failure(code) => (*code, RETRYABLE.contains(code)),
        Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => ("server_error", true),
    };
    Answer {
        parts: vec![Part::Problem {
            code: code.to_owned(),
            message: words(code).to_owned(),
            retryable,
        }],
        scope: None,
        line: None,
        depends: Vec::new(),
        drew_on: Vec::new(),
    }
}

fn question_of(input: &Outgoing) -> Result<String> {
    let question = utf16::trim(&input.text).to_owned();
    if question.is_empty()
        || question.chars().any(|c| utf16::is_iso_control(c) && c != '\n')
        || !uuid_shaped(&input.operation_id)
    {
        return Err(Error::Failure("invalid_question"));
    }
    if utf16::utf16_len(&question) > LONGEST {
        return Err(Error::Failure("ai_message_too_long"));
    }
    Ok(question)
}
