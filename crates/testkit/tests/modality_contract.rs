use std::sync::Arc;

use wordperch_testkit::provider::modality::{
    ImageDescriptionProvider, ImageSubject, SpeechProvider, SpeechSubject, Subject, TranscriptionProvider,
    TranscriptionSubject,
};
use wordperch_testkit::provider::standin::{
    self, StandIn, StandInImageDescription, StandInSpeech, StandInTranscription,
};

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

counted!(StandInSpeech, StandInTranscription, StandInImageDescription);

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
