mod account;
mod events;
mod models;
mod plan;

#[cfg(test)]
mod tests;

use account::Account;
use events::Events;
use wordperch_harness::{Failure, Input, Operation, OperationKind, Output, Problem, Replies, Support, Translator};

#[derive(Debug)]
enum Claude {
    Account(Account),
    Task(Box<Events>),
}

impl Translator for Claude {
    fn support() -> Support {
        Support {
            revision: wordperch_harness::REVISION,
            operations: vec![OperationKind::Account, OperationKind::Task, OperationKind::Models],
            tasks: ["explain", "ask", "quiz", "recap", "xray", "word"]
                .map(Into::into)
                .into(),
            streaming: false,
            reasoning: true,
            chooses_model: true,
            images: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        match operation {
            Operation::Account => {
                replies.push(Output::CloseInput);
                Ok(Self::Account(Account::default()))
            }
            Operation::Task(task) => {
                replies.write(task.prompt);
                replies.push(Output::CloseInput);
                Ok(Self::Task(Box::new(Events::new(
                    task.program_version,
                    task.model,
                    task.tools,
                ))))
            }
            Operation::Models(printed) => {
                replies.push(Output::Models(models::listed(printed.as_deref().unwrap_or_default())));
                replies.finish("");
                Ok(Self::Account(Account::default()))
            }
            Operation::Conversation(_) => Err(Problem::Unsupported.because("has no live voice")),
        }
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match (self, input) {
            (Self::Account(account), Input::Line(line)) => account.line(&line),
            (Self::Account(account), Input::Exited(_)) => account.exited(replies),
            (Self::Task(events), Input::Line(line)) => events.line(&line, replies),
            (Self::Task(events), Input::Exited(_)) => events.exited(replies),
            (_, Input::Stop) => replies.fail(Problem::Cancelled.because("was stopped")),
            (_, Input::Audio(_) | Input::Text(_) | Input::Noticed(_) | Input::Returned(_) | Input::Interrupt) => {}
        }
    }
}

wordperch_harness::translator!(Claude);
