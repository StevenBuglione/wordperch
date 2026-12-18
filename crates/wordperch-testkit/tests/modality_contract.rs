//! Each modality's stand-in passes its contract (Kotlin `ModalityStandInsTest`), so #104, #72 and live voice start from
//! a provider that already does.

use std::sync::Arc;

use wordperch_testkit::provider::modality::{
    ImageDescriptionProvider, ImageSubject, SpeechProvider, SpeechSubject, Subject, TranscriptionProvider,
    TranscriptionSubject,
};
use wordperch_testkit::provider::standin::{
    self, StandIn, StandInImageDescription, StandInRealtimeVoice, StandInSpeech, StandInTranscription,
};
use wordperch_testkit::provider::voice::{ActionSubject, RealtimeVoiceProvider, Turns, VoiceSubject, VoiceTurns};
use wordperch_testkit::provider::{BoxFuture, Declaration};

const PASSAGE: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";

/// A stand-in and its counters, for the shared checks.
struct Opened<P>(P);

trait Counted {
    fn stand_in(&self) -> &StandIn;
}

macro_rules! counted {
    ($($provider:ty),*) => {
        $(impl Counted for $provider {
            fn stand_in(&self) -> &StandIn {
                &self.stand_in
            }
        })*
    };
}

counted!(
    StandInSpeech,
    StandInTranscription,
    StandInImageDescription,
    StandInRealtimeVoice
);

impl<P: Counted + Send + Sync> Subject for Opened<P> {
    fn sent(&self) -> usize {
        self.0.stand_in().sent()
    }

    fn stall_next(&self) {
        self.0.stand_in().stall_next();
    }
}

mod speech {
    use super::*;

    impl SpeechSubject for Opened<StandInSpeech> {
        fn provider(&self) -> &dyn SpeechProvider {
            &self.0
        }

        fn text(&self) -> &'static str {
            "Mara left the old iron key with Jory beside the river."
        }
    }

    async fn open() -> Arc<dyn SpeechSubject> {
        Arc::new(Opened(StandInSpeech::default()))
    }

    wordperch_testkit::speech_contract!(open);
}

mod transcription {
    use super::*;

    impl TranscriptionSubject for Opened<StandInTranscription> {
        fn provider(&self) -> &dyn TranscriptionProvider {
            &self.0
        }

        fn audio(&self) -> Vec<u8> {
            b"OggS-synthetic-recording".to_vec()
        }

        fn media_type(&self) -> &'static str {
            "audio/ogg"
        }

        fn words(&self) -> &str {
            standin::WORDS
        }
    }

    async fn open() -> Arc<dyn TranscriptionSubject> {
        Arc::new(Opened(StandInTranscription::default()))
    }

    wordperch_testkit::transcription_contract!(open);
}

mod image_description {
    use super::*;

    impl ImageSubject for Opened<StandInImageDescription> {
        fn provider(&self) -> &dyn ImageDescriptionProvider {
            &self.0
        }

        fn image(&self) -> Vec<u8> {
            let mut png = vec![0x89, b'P', b'N', b'G'];
            png.resize(2004, 0);
            png
        }

        fn media_type(&self) -> &'static str {
            "image/png"
        }

        fn context(&self) -> Vec<String> {
            vec![
                "An iron key on a riverbank.".into(),
                "Figure 3: The key Mara left behind.".into(),
            ]
        }
    }

    async fn open() -> Arc<dyn ImageSubject> {
        Arc::new(Opened(StandInImageDescription::default()))
    }

    wordperch_testkit::image_description_contract!(open);
}

impl VoiceSubject for Opened<StandInRealtimeVoice> {
    fn provider(&self) -> &dyn RealtimeVoiceProvider {
        &self.0
    }

    fn passage(&self) -> &str {
        PASSAGE
    }

    fn speech(&self, words: &str, finished: bool) -> Vec<u8> {
        standin::speech(words, finished)
    }

    fn live(&self) -> usize {
        self.0.open_now()
    }
}

/// The live voice stand-in passes the voice contract (#202).
mod realtime_voice {
    use super::*;

    async fn open() -> Arc<dyn VoiceSubject> {
        Arc::new(Opened(StandInRealtimeVoice::default()))
    }

    wordperch_testkit::realtime_voice_contract!(open);
}

/// Declaring an action leaves the voice contract unchanged: with none offered, it proposes none (#202).
mod voice_actions_as_voice {
    use super::*;

    async fn open() -> Arc<dyn VoiceSubject> {
        Arc::new(Opened(StandInRealtimeVoice::new(&["bookmark"])))
    }

    wordperch_testkit::realtime_voice_contract!(open);
}

/// The action stand-in passes the action contract, on its own (#202).
mod actions {
    use super::*;

    struct Actions(StandInRealtimeVoice);

    impl ActionSubject for Actions {
        fn declaration(&self) -> &Declaration {
            wordperch_testkit::provider::modality::ModalityProvider::declaration(&self.0)
        }

        fn turns<'a>(&'a self, reader: &'a str, offered: Vec<String>) -> BoxFuture<'a, Box<dyn Turns>> {
            Box::pin(async move {
                let turns = VoiceTurns::open(&self.0, reader, PASSAGE, offered, standin::speech).await;
                Box::new(turns) as Box<dyn Turns>
            })
        }

        fn asking(&self, action: &str) -> String {
            format!("Please {action} this page.")
        }

        fn declining(&self, action: &str) -> String {
            format!("Don't {action} this yet.")
        }

        fn passage(&self) -> &str {
            PASSAGE
        }
    }

    async fn open() -> Arc<dyn ActionSubject> {
        Arc::new(Actions(StandInRealtimeVoice::new(&["bookmark"])))
    }

    wordperch_testkit::action_contract!(open);
}
