use super::{Checked, Finding};
use crate::manifest::READING_ALOUD;
use crate::speech::places::{Place, can_follow};
use crate::test_host::{ServiceFault, ServiceSent, TestHost};
use crate::{MOST_TEXT, Plugin, SpeechFailure, SpeechRequest};

pub const TEXT: &str = "Mara left the key beside the river.";
const MOST_VOICES: usize = 500;
const LONGEST_ID: usize = 200;
const LONGEST_NAME: usize = 100;
const WAIT: u32 = 7;

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(READING_ALOUD, problem, fix))
}

fn passage(text: &str, voice: &str, speed_percent: u32) -> SpeechRequest {
    SpeechRequest {
        text: text.to_owned(),
        voice: voice.to_owned(),
        language: None,
        speed_percent,
    }
}

fn voice<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Result<String, Finding> {
    let voices = host().voices().or_else(|failure| {
        wrong(
            &format!("voices() failed on the answers you recorded: {failure:?}"),
            "Record the answer your service gives when it lists voices, and return those voices.",
        )
    })?;
    voices.into_iter().next().map_or_else(
        || {
            wrong(
                "voices() returned no voice, so a reader has nothing to choose",
                "Return at least one voice. If the service can't list them, let the owner name them in a setting.",
            )
        },
        |voice| Ok(voice.id),
    )
}

fn asked<P: Plugin + Default>(host: &TestHost<P>) -> String {
    let sent = host.service_sent();
    let to_service = sent.iter().map(|one| match one {
        ServiceSent::Request { path, body, .. } => format!("{path} {}", String::from_utf8_lossy(body)),
        ServiceSent::Message(message) => format!("{message:?}"),
        ServiceSent::Connected(path) => path.clone(),
        ServiceSent::Closed => String::new(),
    });
    let elsewhere = host.sent().into_iter().map(|one| format!("{one:?}"));
    to_service.chain(elsewhere).collect::<Vec<_>>().join("\n")
}

fn uses_a_service<P: Plugin + Default>(host: fn() -> TestHost<P>) -> bool {
    host().manifest().service.is_some()
}

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let manifest = host().manifest();
    if manifest.provides.iter().any(|one| one.contract == READING_ALOUD) {
        return Ok(());
    }
    wrong(
        "plugin.json doesn't say the plugin reads aloud, so WordPerch never offers it",
        r#"Add "provides": [{ "contract": "reading-aloud", "version": 1 }] to plugin.json."#,
    )
}

pub fn voices_can_be_chosen<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    voice(host)?;
    let voices = host().voices().unwrap_or_default();
    if voices.len() > MOST_VOICES {
        return wrong(
            &format!(
                "voices() returned {} voices; WordPerch keeps {MOST_VOICES}",
                voices.len()
            ),
            "Return the voices readers are most likely to want.",
        );
    }
    for (index, one) in voices.iter().enumerate() {
        if one.id.is_empty() || one.id.len() > LONGEST_ID {
            return wrong(
                &format!("the voice named '{}' has an id WordPerch drops", one.name),
                &format!("Give every voice an id of 1 to {LONGEST_ID} characters."),
            );
        }
        if one.name.trim().is_empty() || one.name.chars().count() > LONGEST_NAME {
            return wrong(
                &format!("the voice '{}' has no name a reader could choose it by", one.id),
                &format!("Give every voice a name of 1 to {LONGEST_NAME} characters. Its id will do."),
            );
        }
        if voices.iter().take(index).any(|other| other.id == one.id) {
            return wrong(
                &format!("two voices share the id '{}', so choosing one is a guess", one.id),
                "Return each voice once, with an id of its own.",
            );
        }
    }
    Ok(())
}

pub fn a_passage_becomes_audio<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let voice = voice(host)?;
    let host = host();
    let (_, parts) = host.speak(passage(TEXT, &voice, 100)).or_else(|failure| {
        wrong(
            &format!("speak() failed on the answers you recorded: {failure:?}"),
            "Record the audio your service sends for a passage, and return a Reading that passes it on.",
        )
    })?;
    if parts.iter().all(Vec::is_empty) {
        return wrong(
            "the reading ended without any audio",
            "Return each part of the service's answer from Reading::next, and None only after the last one.",
        );
    }
    let asked = asked(&host);
    if !asked.contains(TEXT) {
        return wrong(
            "the service was never sent the passage as WordPerch gave it",
            "Send SpeechRequest::text unchanged. The reader hears exactly what is on the page.",
        );
    }
    if !asked.contains(&voice) {
        return wrong(
            &format!("the service was never told to use the voice '{voice}' the reader chose"),
            "Send SpeechRequest::voice with the passage.",
        );
    }
    Ok(())
}

pub fn every_speed_and_length_is_accepted<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let voice = voice(host)?;
    for speed in [50, 200] {
        if let Err(failure) = host().speak(passage(TEXT, &voice, speed)) {
            return wrong(
                &format!("speak() failed at {speed}% speed: {failure:?}"),
                "Accept every speed from 50 to 200. Use the nearest one the service offers.",
            );
        }
    }
    let longest = "word ".repeat(MOST_TEXT / 5);
    if let Err(failure) = host().speak(passage(&longest, &voice, 100)) {
        return wrong(
            &format!("speak() failed on a passage of {MOST_TEXT} characters: {failure:?}"),
            &format!("Accept up to {MOST_TEXT} characters. Split the text if the service takes less at a time."),
        );
    }
    Ok(())
}

pub fn a_refusal_keeps_its_meaning<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    if !uses_a_service(host) {
        return Ok(());
    }
    let voice = voice(host)?;
    for (status, expected, means) in [
        (401, SpeechFailure::KeyRejected, "the owner's key was refused"),
        (402, SpeechFailure::OutOfCredit, "the account has no credit left"),
        (
            429,
            SpeechFailure::Busy(Some(WAIT)),
            "it is busy, and says when to try again",
        ),
        (503, SpeechFailure::Unavailable, "it is down"),
    ] {
        let fault = ServiceFault::Status {
            status,
            retry_after: Some(WAIT),
            body: String::new(),
        };
        let host = host().with_service_fault(fault);
        let told = host.speak(passage(TEXT, &voice, 100));
        let connects = host
            .service_sent()
            .iter()
            .any(|one| matches!(one, ServiceSent::Connected(_)));
        if connects && status != 401 {
            continue;
        }
        if told != Err(expected.clone()) {
            let told = told.map_or_else(|failure| format!("SpeechFailure::{failure:?}"), |_| "audio".to_owned());
            return wrong(
                &format!("when the service answers {status} ({means}), speak() gives {told}"),
                &format!("Return SpeechFailure::{expected:?}. SpeechFailure::from_status does this."),
            );
        }
    }
    Ok(())
}

pub fn only_audio_is_played<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    if !uses_a_service(host) {
        return Ok(());
    }
    let voice = voice(host)?;
    let page = |status| ServiceFault::Status {
        status,
        retry_after: None,
        body: format!("<html>{TEXT}</html>"),
    };
    for status in [200, 418] {
        match host()
            .with_service_fault(page(status))
            .speak(passage(TEXT, &voice, 100))
        {
            Ok(_) => {
                return wrong(
                    &format!("a web page sent with status {status} was passed on as audio"),
                    "Check the answer's status and content type before returning a Reading.",
                );
            }
            Err(failure) if format!("{failure:?}").contains(TEXT) => {
                return wrong(
                    "a failure repeats the passage, and failures go to the owner's log",
                    "Leave the service's answer and the reader's text out of SpeechFailure::Failed.",
                );
            }
            Err(_) => {}
        }
    }
    Ok(())
}

pub fn a_reading_cut_short_is_a_failure<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    if !uses_a_service(host) {
        return Ok(());
    }
    let voice = voice(host)?;
    let cut = host().with_service_fault(ServiceFault::Cut);
    if cut.speak(passage(TEXT, &voice, 100)).is_ok() {
        return wrong(
            "the connection ended early, and the reading looked complete",
            "Return the error from Incoming::read or Session::receive out of Reading::next. None means the end.",
        );
    }
    Ok(())
}

pub fn the_passage_is_never_kept<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let voice = voice(host)?;
    let host = host();
    drop(host.speak(passage(TEXT, &voice, 100)));
    if format!("{:?}", host.logs()).contains(TEXT) {
        return wrong(
            "the passage was written to the log, which the owner can read",
            "Take the reader's text out of every log call.",
        );
    }
    if format!("{:?}", host.storage()).contains(TEXT) {
        return wrong(
            "the passage was kept in storage",
            "Don't store the reader's text. Keep a digest from wordperch_plugin::sha256 if you need to compare it.",
        );
    }
    Ok(())
}

pub fn words_are_where_they_say<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    let voice = voice(host)?;
    let told = host().word_times(passage(TEXT, &voice, 100)).or_else(|failure| {
        wrong(
            &format!("speak() failed on the answers you recorded: {failure:?}"),
            "Record an answer with word times for the passage, in the form your service sends them.",
        )
    })?;
    let words = told.unwrap_or_default();
    if words.is_empty() {
        return wrong(
            "the plugin exports word_times, and the reading told no word",
            "Return true from Reading::tells_words, and the words from Reading::words as they arrive.",
        );
    }
    let text: Vec<char> = TEXT.chars().collect();
    let mut last = None;
    for word in words {
        let place = Place {
            start: word.start,
            end: word.end,
            from_ms: word.from_ms,
            to_ms: word.to_ms,
        };
        if !can_follow(&text, last, place) {
            return wrong(
                &format!("WordPerch leaves out {word:?}, so that word is never marked"),
                "Give whole words in order, as characters of SpeechRequest::text. WordPlaces finds them for you.",
            );
        }
        last = Some(place);
    }
    Ok(())
}

#[macro_export]
macro_rules! reading_aloud_contract {
    ($host:ident, word_times) => {
        $crate::reading_aloud_contract!($host);
        $crate::__contract_tests! { reading_aloud_word_times_contract, "reading-aloud", $host, $crate::contract::reading_aloud;
            words_are_where_they_say,
        }
    };
    ($host:ident) => {
        $crate::__contract_tests! { reading_aloud_contract, "reading-aloud", $host, $crate::contract::reading_aloud;
            the_manifest_declares_it,
            voices_can_be_chosen,
            a_passage_becomes_audio,
            every_speed_and_length_is_accepted,
            a_refusal_keeps_its_meaning,
            only_audio_is_played,
            a_reading_cut_short_is_a_failure,
            the_passage_is_never_kept,
        }
    };
}
