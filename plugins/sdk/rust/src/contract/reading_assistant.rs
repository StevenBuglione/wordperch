use super::{Checked, Finding};
use crate::test_host::TestHost;
use crate::{Passage, Plugin};

pub const NAME: &str = "reading-assistant";
pub const PASSAGE: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";
const NOBODY: &str = "no-such-assistant";

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(NAME, problem, fix))
}

fn passage() -> Passage {
    Passage {
        href: "chapter-1.xhtml".to_owned(),
        text: PASSAGE.to_owned(),
    }
}

fn offered<P: Plugin + Default>(host: &TestHost<P>) -> Result<Vec<String>, Finding> {
    let contributions = host.start().or_else(|problem| {
        wrong(
            &format!("the plugin can't start: {problem}"),
            "Fix what the message names in start().",
        )
    })?;
    let ids: Vec<String> = contributions.reading_assistants.into_iter().map(|one| one.id).collect();
    if ids.is_empty() {
        return wrong(
            "start() offers no reading assistant",
            "Add .reading_assistant(id, model, destination) to the contributions start() returns.",
        );
    }
    Ok(ids)
}

fn quoted(what: &str, words: &str, quote: &str) -> Checked {
    if words.trim().is_empty() {
        return wrong(
            &format!("the {what} is empty"),
            "Return an error when the model gives nothing usable.",
        );
    }
    if quote.trim().is_empty() || !PASSAGE.contains(quote) {
        return wrong(
            &format!("the {what} quotes '{quote}', which isn't in the passage word for word"),
            "Copy the quote from the passage exactly, and return an error when the model invents one.",
        );
    }
    Ok(())
}

pub fn an_offered_assistant_is_ready<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    for id in offered(&host)? {
        if !host.assistant_ready(&id) {
            return wrong(
                &format!("the assistant '{id}' says it isn't ready, so WordPerch never calls it"),
                "Return true from assistant_ready when the model answers. Record that answer in the test host.",
            );
        }
    }
    Ok(())
}

pub fn questions_quote_the_passage<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    for id in offered(&host)? {
        let question = host.study_question(&id, passage()).or_else(|failure| {
            wrong(
                &format!("study_question() failed: {failure}"),
                "Record a model answer that quotes contract::reading_assistant::PASSAGE, and return its question.",
            )
        })?;
        quoted("study question", &question.question, &question.quote)?;
    }
    Ok(())
}

pub fn summaries_quote_the_passage<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    for id in offered(&host)? {
        let summary = host.chapter_summary(&id, passage(), "en").or_else(|failure| {
            wrong(
                &format!("chapter_summary() failed: {failure}"),
                "Record a model answer that quotes contract::reading_assistant::PASSAGE, and return its summary.",
            )
        })?;
        quoted("chapter summary", &summary.summary, &summary.quote)?;
    }
    Ok(())
}

pub fn an_unknown_assistant_is_refused<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    offered(&host)?;
    let answers = host.assistant_ready(NOBODY)
        || host.study_question(NOBODY, passage()).is_ok()
        || host.chapter_summary(NOBODY, passage(), "en").is_ok();
    if answers {
        return wrong(
            "the plugin answers for an assistant it never offered",
            "Compare the id with your own first, and return an error for any other.",
        );
    }
    Ok(())
}

pub fn the_passage_is_never_kept<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    for id in offered(&host)? {
        drop(host.study_question(&id, passage()));
        drop(host.chapter_summary(&id, passage(), "en"));
    }
    if format!("{:?}", host.logs()).contains(PASSAGE) {
        return wrong(
            "the passage was written to the log, which the owner can read",
            "Take the reader's text out of every log call.",
        );
    }
    if format!("{:?}", host.storage()).contains(PASSAGE) {
        return wrong(
            "the passage was kept in storage",
            "Don't store the reader's text. Keep a digest from wordperch_plugin::sha256 if you need to compare it.",
        );
    }
    Ok(())
}

#[macro_export]
macro_rules! reading_assistant_contract {
    ($host:ident) => {
        $crate::__contract_tests! { reading_assistant_contract, "reading-assistant", $host,
            $crate::contract::reading_assistant;
            an_offered_assistant_is_ready,
            questions_quote_the_passage,
            summaries_quote_the_passage,
            an_unknown_assistant_is_refused,
            the_passage_is_never_kept,
        }
    };
}
