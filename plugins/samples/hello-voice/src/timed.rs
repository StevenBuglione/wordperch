use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use wordperch_plugin::service::Incoming;
use wordperch_plugin::{Audio, Reading, SpeechFailure, SpeechRequest, Word, WordPlaces};

use crate::speech;

pub(crate) const TIMED: &str = "v1/audio/speech/timed";
const LINES: &str = "application/x-ndjson";
const LONGEST_LINE: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Line {
    audio: String,
    #[serde(default)]
    words: Vec<Spoken>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spoken {
    word: String,
    from_ms: u32,
    to_ms: u32,
}

struct Timed {
    incoming: Incoming,
    held: Vec<u8>,
    places: WordPlaces,
    words: Vec<Word>,
}

fn unreadable() -> SpeechFailure {
    SpeechFailure::Failed("The speech service's answer couldn't be read.".to_owned())
}

impl Timed {
    fn line(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        loop {
            if let Some(end) = self.held.iter().position(|byte| *byte == b'\n') {
                let rest = self.held.split_off(end + 1);
                return Ok(Some(std::mem::replace(&mut self.held, rest)));
            }
            match self.incoming.read()? {
                Some(part) if self.held.len() + part.len() <= LONGEST_LINE => self.held.extend(part),
                None if self.held.is_empty() => return Ok(None),
                _ => return Err(unreadable()),
            }
        }
    }
}

impl Reading for Timed {
    fn audio(&self) -> Audio {
        Audio::Mp3
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        let Some(line) = self.line()? else {
            return Ok(None);
        };
        let line: Line = serde_json::from_slice(&line).map_err(|_| unreadable())?;
        for spoken in line.words {
            self.words
                .extend(self.places.word(&spoken.word, spoken.from_ms, spoken.to_ms));
        }
        STANDARD.decode(line.audio).map(Some).map_err(|_| unreadable())
    }

    fn tells_words(&self) -> bool {
        true
    }

    fn words(&mut self) -> Vec<Word> {
        std::mem::take(&mut self.words)
    }
}

pub(crate) fn speak(model: &str, request: &SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
    let incoming = speech::asked(TIMED, model, request)?;
    if incoming.answer().content_type.as_deref() != Some(LINES) {
        return Ok(Box::new(speech::played(incoming)?));
    }
    Ok(Box::new(Timed {
        incoming,
        held: Vec::new(),
        places: WordPlaces::new(&request.text),
        words: Vec::new(),
    }))
}
