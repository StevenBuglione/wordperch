#![expect(clippy::expect_used, reason = "contract tests fail by panicking")]

mod choices;
mod receipts;
mod times;

use std::sync::Arc;
use std::time::Duration;

use crate::{Audio, Failure, MOST_TEXT, Reading, Request, Speaker};

pub use times::{
    WORDS, a_voice_without_times_says_so, a_word_past_the_sound_is_never_told, silence,
    word_times_arrive_with_the_audio,
};

pub use choices::{a_changed_destination_needs_a_new_yes, the_service_keeps_its_key_until_it_is_replaced};
pub use receipts::{
    a_pause_a_book_a_voice_or_an_address_starts_another, a_stretch_of_listening_is_one_receipt,
    receipts_are_each_readers_own, receipts_are_kept_for_thirty_days,
};

pub const KEY: &str = "synthetic-speech-key";
pub const VOICE: &str = "alto";
pub const FIRST: &[u8] = b"first part of the audio";
pub const LAST: &[u8] = b"last part of the audio";
pub const TEXT: &str = "Mara left the key beside the river.";
const SOON: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Audio,
    Timed,
    Late,
    Cut,
    Page,
    Refuses { status: u16, code: &'static str },
}

pub trait Service: Send + Sync {
    fn replies(&self, reply: Reply);
    fn finishes(&self);
    fn asked(&self) -> Vec<String>;
    fn abandoned(&self) -> bool;
}

#[derive(Clone)]
pub struct Bench {
    pub service: Arc<dyn Service>,
    pub speaker: Arc<dyn Speaker>,
}

impl std::fmt::Debug for Bench {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bench")
            .field("speaker", &self.speaker)
            .finish_non_exhaustive()
    }
}

impl Bench {
    async fn speaks(&self, text: &str) -> Result<Box<dyn Reading>, Failure> {
        let request = Request {
            text: text.to_owned(),
            voice: VOICE.to_owned(),
            language: None,
            speed_percent: 100,
        };
        self.speaker.speak(request).await
    }
}

pub async fn audio_arrives_before_the_service_has_finished(bench: Bench) {
    bench.service.replies(Reply::Audio);
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    assert_eq!(reading.audio(), Audio::Mp3);
    assert_eq!(reading.next().await, Ok(Some(FIRST.to_vec())));
    bench.service.finishes();
    assert_eq!(reading.next().await, Ok(Some(LAST.to_vec())));
    assert_eq!(reading.next().await, Ok(None));
    assert_eq!(reading.next().await, Ok(None));
    let asked = bench.service.asked().join("\n");
    assert!(asked.contains(TEXT) && asked.contains(VOICE), "{asked}");
}

pub async fn voices_are_listed(bench: Bench) {
    let voices = bench.speaker.voices().await.expect("voices");
    assert!(voices.iter().any(|voice| voice.id == VOICE), "{voices:?}");
}

pub async fn every_refusal_keeps_its_meaning(bench: Bench) {
    let refused = |status, code| Reply::Refuses { status, code };
    for (reply, expected) in [
        (refused(401, "invalid_api_key"), Failure::KeyRejected),
        (refused(402, "billing"), Failure::OutOfCredit),
        (refused(429, "insufficient_quota"), Failure::OutOfCredit),
        (refused(429, "rate_limit_exceeded"), Failure::Busy(Some(7))),
        (refused(400, "voice_not_found"), Failure::UnknownVoice),
        (refused(400, "content_policy_violation"), Failure::TextRefused),
        (refused(503, "overloaded"), Failure::Unavailable),
    ] {
        bench.service.replies(reply);
        assert_eq!(bench.speaks(TEXT).await.err(), Some(expected), "{reply:?}");
    }
}

pub async fn a_failure_never_repeats_the_key_or_the_text(bench: Bench) {
    for reply in [
        Reply::Page,
        Reply::Refuses {
            status: 418,
            code: "echo",
        },
    ] {
        bench.service.replies(reply);
        let failure = bench.speaks(TEXT).await.expect_err("refused");
        let told = format!("{failure} {failure:?}");
        assert!(!told.contains(KEY) && !told.contains(TEXT), "{told}");
    }
}

pub async fn a_reading_that_is_cut_off_is_not_complete(bench: Bench) {
    bench.service.replies(Reply::Cut);
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    let mut outcome = reading.next().await;
    while let Ok(Some(_)) = outcome {
        outcome = reading.next().await;
    }
    assert!(outcome.is_err(), "a cut answer read as complete");
}

pub async fn dropping_a_reading_stops_the_request(bench: Bench) {
    bench.service.replies(Reply::Audio);
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    assert_eq!(reading.next().await, Ok(Some(FIRST.to_vec())));
    drop(reading);
    let deadline = std::time::Instant::now() + SOON;
    while !bench.service.abandoned() {
        assert!(std::time::Instant::now() < deadline, "the service is still being read");
        std::future::poll_fn(|context| {
            context.waker().wake_by_ref();
            std::task::Poll::Ready(())
        })
        .await;
        std::thread::yield_now();
    }
}

pub async fn text_beyond_the_limit_is_never_sent(bench: Bench) {
    for text in ["  ", "a".repeat(MOST_TEXT + 1).as_str()] {
        assert_eq!(bench.speaks(text).await.err(), Some(Failure::TextRefused));
    }
    assert_eq!(bench.service.asked(), Vec::<String>::new());
}

#[macro_export]
macro_rules! speech_contract {
    ($bench:path) => {
        $crate::speech_contract!(@tests $bench;
            audio_arrives_before_the_service_has_finished,
            voices_are_listed,
            every_refusal_keeps_its_meaning,
            a_failure_never_repeats_the_key_or_the_text,
            a_reading_that_is_cut_off_is_not_complete,
            dropping_a_reading_stops_the_request,
            text_beyond_the_limit_is_never_sent,
        );
    };
    (@tests $bench:path; $($name:ident,)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $name() {
                let (bench, _held) = $bench().await;
                $crate::contract::$name(bench).await;
            }
        )*
    };
}

#[macro_export]
macro_rules! speech_times_contract {
    ($bench:path) => {
        $crate::speech_contract!(@tests $bench;
            word_times_arrive_with_the_audio,
            a_word_past_the_sound_is_never_told,
            a_voice_without_times_says_so,
        );
    };
}

#[macro_export]
macro_rules! speech_choices_contract {
    ($db:ty, $choices:ty, $fresh:expr) => {
        #[test]
        fn a_changed_destination_needs_a_new_yes() -> Result<(), String> {
            $crate::contract::a_changed_destination_needs_a_new_yes::<$db, $choices>(&$fresh)
        }

        #[test]
        fn the_service_keeps_its_key_until_it_is_replaced() -> Result<(), String> {
            $crate::contract::the_service_keeps_its_key_until_it_is_replaced::<$db, $choices>(&$fresh)
        }
    };
}

#[macro_export]
macro_rules! speech_receipts_contract {
    ($db:ty, $receipts:ty, $fresh:expr) => {
        $crate::speech_receipts_contract!(@tests $db, $receipts, $fresh;
            a_stretch_of_listening_is_one_receipt,
            a_pause_a_book_a_voice_or_an_address_starts_another,
            receipts_are_each_readers_own,
            receipts_are_kept_for_thirty_days,
        );
    };
    (@tests $db:ty, $receipts:ty, $fresh:expr; $($name:ident,)*) => {
        $(
            #[test]
            fn $name() -> Result<(), String> {
                $crate::contract::$name::<$db, $receipts>(&$fresh)
            }
        )*
    };
}
