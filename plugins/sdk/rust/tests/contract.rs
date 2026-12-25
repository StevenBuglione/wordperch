use std::marker::PhantomData;

use wordperch_plugin::contract::{Checked, Finding, reading_aloud, reading_assistant, run};
use wordperch_plugin::service::{self, Incoming, Message, ServiceError, Session};
use wordperch_plugin::test_host::{ServiceAnswer, ServiceSession, TestHost};
use wordperch_plugin::{
    Audio, Contributions, Destination, Passage, Plugin, Question, Reading, SpeechFailure, SpeechRequest, Summary,
    Voice, Word, WordPlaces, log, storage,
};

const SPEAKS: &str = r#"{"id":"voice","name":"Voice","version":"1.0.0","api":2,"apiMinor":1,
    "permissions":["text:read","network:service","storage"],"provides":[{"contract":"reading-aloud","version":1}],
    "service":{"label":"Speech service","paths":["speak","live"]},
    "data":{"sends":"Text","to":"The service","kept":"Nothing","paidBy":"OWNER","signIn":"OWNER_KEY"}}"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    NoVoices,
    SameVoices,
    NamelessVoice,
    Silent,
    OtherText,
    OtherVoice,
    SlowOnly,
    ShortOnly,
    StatusIgnored,
    StatusLost,
    CutHidden,
    Logs,
    Keeps,
    RepeatsText,
    Panics,
}

trait Broken {
    const FAULT: Fault;
}

macro_rules! broken {
    ($($name:ident),*) => {
        $(
            #[derive(Default)]
            struct $name;

            impl Broken for $name {
                const FAULT: Fault = Fault::$name;
            }
        )*
    };
}

broken!(
    NoVoices,
    SameVoices,
    NamelessVoice,
    Silent,
    OtherText,
    OtherVoice,
    SlowOnly,
    ShortOnly,
    StatusIgnored,
    StatusLost,
    CutHidden,
    Logs,
    Keeps,
    RepeatsText,
    Panics
);

#[derive(Default)]
struct Sound;

impl Broken for Sound {
    const FAULT: Fault = Fault::None;
}

#[derive(Default)]
struct Speaks<B>(PhantomData<B>);

struct Spoken {
    incoming: Incoming,
    fault: Fault,
}

impl Reading for Spoken {
    fn audio(&self) -> Audio {
        Audio::Mp3
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        if self.fault == Fault::Silent {
            return Ok(None);
        }
        if self.fault == Fault::CutHidden {
            return Ok(self.incoming.read().unwrap_or(None));
        }
        Ok(self.incoming.read()?)
    }
}

fn not_audio(page: &[u8], fault: Fault) -> SpeechFailure {
    let repeated = if fault == Fault::RepeatsText {
        page
    } else {
        b"not audio"
    };
    SpeechFailure::Failed(String::from_utf8_lossy(repeated).into_owned())
}

fn voice(id: &str, name: &str) -> Voice {
    Voice {
        id: id.into(),
        name: name.into(),
        language: None,
    }
}

impl<B: Broken> Plugin for Speaks<B> {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        if B::FAULT == Fault::NoVoices {
            return Ok(Vec::new());
        }
        if B::FAULT == Fault::NamelessVoice {
            return Ok(vec![voice("alto", " ")]);
        }
        let second = if B::FAULT == Fault::SameVoices { "alto" } else { "tenor" };
        Ok(vec![voice("alto", "Alto"), voice(second, "Tenor")])
    }

    fn speak(&self, request: SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
        let fault = B::FAULT;
        assert!(fault != Fault::Panics, "a table was empty");
        if (fault == Fault::SlowOnly && request.speed_percent > 100)
            || (fault == Fault::ShortOnly && request.text.len() > 1000)
        {
            return Err(SpeechFailure::TextRefused);
        }
        if fault == Fault::Logs {
            log::info(&format!("reading {}", request.text));
        }
        if fault == Fault::Keeps {
            storage::put("last", &request.text).map_err(SpeechFailure::Failed)?;
        }
        let text = if fault == Fault::OtherText {
            "Hello."
        } else {
            &request.text
        };
        let voice = if fault == Fault::OtherVoice {
            "bass"
        } else {
            &request.voice
        };
        let mut incoming = service::post("speak", "text/plain", format!("{voice}: {text}").into_bytes())?;
        let answer = incoming.answer();
        if fault != Fault::StatusIgnored {
            match SpeechFailure::from_status(answer.status, answer.retry_after) {
                Some(_) if fault == Fault::StatusLost => return Err(SpeechFailure::Failed("no".into())),
                Some(failure) => return Err(failure),
                None if answer.content_type.as_deref() != Some("audio/mpeg") => {
                    return Err(not_audio(&incoming.all(1000)?, fault));
                }
                None => {}
            }
        }
        Ok(Box::new(Spoken { incoming, fault }))
    }
}

fn speaks<B: Broken + Default>() -> TestHost<Speaks<B>> {
    TestHost::new(SPEAKS).with_service_answer(ServiceAnswer::post("speak", 200, "audio/mpeg", &[b"one", b"two"]))
}

fn sound() -> TestHost<Speaks<Sound>> {
    speaks()
}

wordperch_plugin::reading_aloud_contract!(sound);

type Host<P> = fn() -> TestHost<P>;
type Check<P> = fn(Host<P>) -> Checked;

fn aloud<P: Plugin + Default>(host: Host<P>) -> Option<Finding> {
    let checks: [Check<P>; 8] = [
        reading_aloud::the_manifest_declares_it,
        reading_aloud::voices_can_be_chosen,
        reading_aloud::a_passage_becomes_audio,
        reading_aloud::every_speed_and_length_is_accepted,
        reading_aloud::a_refusal_keeps_its_meaning,
        reading_aloud::only_audio_is_played,
        reading_aloud::a_reading_cut_short_is_a_failure,
        reading_aloud::the_passage_is_never_kept,
    ];
    checks
        .into_iter()
        .find_map(|check| run("reading-aloud", || check(host)).err())
}

fn explained(found: Option<Finding>, problem: &str, fix: &str) {
    let Some(found) = found else {
        assert_eq!("no finding", problem);
        return;
    };
    assert!(found.problem.contains(problem), "{found}");
    assert!(found.fix.contains(fix), "{found}");
    assert_eq!(Finding::all_in(&format!("noise\n{found}\nmore")), [found]);
}

#[test]
fn every_way_to_break_reading_aloud_is_explained() {
    explained(aloud(speaks::<NoVoices>), "returned no voice", "at least one voice");
    explained(
        aloud(speaks::<SameVoices>),
        "two voices share the id 'alto'",
        "each voice once",
    );
    explained(
        aloud(speaks::<NamelessVoice>),
        "'alto' has no name",
        "a name of 1 to 100",
    );
    explained(aloud(speaks::<Silent>), "without any audio", "Reading::next");
    explained(
        aloud(speaks::<OtherText>),
        "never sent the passage",
        "SpeechRequest::text unchanged",
    );
    explained(
        aloud(speaks::<OtherVoice>),
        "the voice 'alto' the reader chose",
        "SpeechRequest::voice",
    );
    explained(aloud(speaks::<SlowOnly>), "at 200% speed", "from 50 to 200");
    explained(
        aloud(speaks::<ShortOnly>),
        "a passage of 4000 characters",
        "Split the text",
    );
    explained(
        aloud(speaks::<StatusIgnored>),
        "answers 402",
        "SpeechFailure::OutOfCredit",
    );
    explained(aloud(speaks::<StatusLost>), "answers 402", "from_status");
    explained(
        aloud(speaks::<RepeatsText>),
        "repeats the passage",
        "out of SpeechFailure::Failed",
    );
    explained(aloud(speaks::<CutHidden>), "looked complete", "None means the end");
    explained(aloud(speaks::<Logs>), "written to the log", "every log call");
    explained(aloud(speaks::<Keeps>), "kept in storage", "Don't store");
    explained(
        aloud(speaks::<Panics>),
        "stopped in the middle of a call: a table was empty",
        "Return an error",
    );
}

#[test]
fn a_manifest_that_does_not_declare_it_is_explained() {
    fn silent() -> TestHost<Speaks<Sound>> {
        TestHost::new(r#"{"id":"voice","name":"Voice","version":"1.0.0","api":2,"permissions":["text:read"]}"#)
    }
    explained(
        aloud(silent),
        "doesn't say the plugin reads aloud",
        r#""contract": "reading-aloud""#,
    );
}

#[test]
fn an_answer_nobody_recorded_is_explained() {
    fn unrecorded() -> TestHost<Speaks<Sound>> {
        TestHost::new(SPEAKS)
    }
    explained(
        aloud(unrecorded),
        "no recorded service answer for POST speak",
        "record that answer",
    );
}

#[derive(Default)]
struct Live;

struct Listening(Session);

impl Reading for Listening {
    fn audio(&self) -> Audio {
        Audio::Ogg
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        match self.0.receive(std::time::Duration::from_secs(5))? {
            Some(Message::Binary(part)) => Ok(Some(part)),
            Some(Message::Text(_)) => Err(SpeechFailure::Failed("not audio".into())),
            None => Ok(None),
        }
    }
}

impl Plugin for Live {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        Ok(vec![voice("alto", "Alto")])
    }

    fn speak(&self, request: SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
        let mut session = service::connect("live")?;
        let ask = format!("{} {}", request.voice, request.text);
        session
            .send(&Message::Text(ask))
            .map_err(|error: ServiceError| SpeechFailure::from(error))?;
        Ok(Box::new(Listening(session)))
    }
}

#[test]
fn a_plugin_that_holds_a_live_connection_can_pass() {
    fn live() -> TestHost<Live> {
        TestHost::new(SPEAKS).with_service_session(ServiceSession::new("live", vec![Message::Binary(b"one".to_vec())]))
    }
    assert_eq!(aloud(live), None);
}

const ASSISTS: &str =
    r#"{"id":"study","name":"Study","version":"1.0.0","api":2,"permissions":["text:read","storage"]}"#;

#[derive(Default)]
struct Assists<const FAULT: u8>;

impl<const FAULT: u8> Plugin for Assists<FAULT> {
    fn start(&self) -> Result<Contributions, String> {
        let none = Contributions::default();
        Ok(if FAULT == 1 {
            none
        } else {
            none.reading_assistant("study", "model", Destination::Local)
        })
    }

    fn assistant_ready(&self, id: &str) -> bool {
        id == "study" && FAULT != 2
    }

    fn study_question(&self, id: &str, passage: Passage) -> Result<Question, String> {
        if id != "study" && FAULT != 3 {
            return Err("no such assistant".into());
        }
        if FAULT == 4 {
            log::warn(&passage.text);
        }
        let quote = if FAULT == 5 {
            "a key under the bridge"
        } else {
            "the old iron key"
        };
        Ok(Question {
            question: "What did Mara leave?".into(),
            quote: quote.into(),
        })
    }

    fn chapter_summary(&self, id: &str, _passage: Passage, _language: &str) -> Result<Summary, String> {
        if id != "study" {
            return Err("no such assistant".into());
        }
        Ok(Summary {
            summary: if FAULT == 6 {
                String::new()
            } else {
                "Mara walks home.".into()
            },
            quote: "Then she walked home.".into(),
        })
    }
}

fn assists<const FAULT: u8>() -> TestHost<Assists<FAULT>> {
    TestHost::new(ASSISTS)
}

fn good() -> TestHost<Assists<0>> {
    assists()
}

wordperch_plugin::reading_assistant_contract!(good);

fn study<P: Plugin + Default>(host: Host<P>) -> Option<Finding> {
    let checks: [Check<P>; 5] = [
        reading_assistant::an_offered_assistant_is_ready,
        reading_assistant::questions_quote_the_passage,
        reading_assistant::summaries_quote_the_passage,
        reading_assistant::an_unknown_assistant_is_refused,
        reading_assistant::the_passage_is_never_kept,
    ];
    checks.into_iter().find_map(|check| check(host).err())
}

#[test]
fn every_way_to_break_an_assistant_is_explained() {
    explained(
        study(assists::<1>),
        "offers no reading assistant",
        ".reading_assistant(",
    );
    explained(study(assists::<2>), "'study' says it isn't ready", "assistant_ready");
    explained(study(assists::<3>), "an assistant it never offered", "Compare the id");
    explained(study(assists::<4>), "written to the log", "every log call");
    explained(study(assists::<5>), "quotes 'a key under the bridge'", "Copy the quote");
    explained(study(assists::<6>), "the chapter summary is empty", "Return an error");
}

struct TellsWords<const CASE: usize>;

impl<const CASE: usize> Default for TellsWords<CASE> {
    fn default() -> Self {
        Self
    }
}

struct Timed {
    parts: Vec<Vec<u8>>,
    words: Vec<Word>,
}

impl Reading for Timed {
    fn audio(&self) -> Audio {
        Audio::Mp3
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        Ok(self.parts.pop())
    }

    fn tells_words(&self) -> bool {
        true
    }

    fn words(&mut self) -> Vec<Word> {
        std::mem::take(&mut self.words)
    }
}

const fn word(start: u32, end: u32, from_ms: u32, to_ms: u32) -> Word {
    Word {
        start,
        end,
        from_ms,
        to_ms,
    }
}

const TOLD: [&[Word]; 7] = [
    &[word(0, 4, 0, 90), word(5, 9, 90, 200), word(29, 34, 200, 400)],
    &[],
    &[word(0, 3, 0, 90)],
    &[word(5, 9, 0, 90), word(0, 4, 90, 200)],
    &[word(0, 4, 50, 90), word(5, 9, 40, 200)],
    &[word(0, 4, 90, 50)],
    &[word(29, 40, 0, 90)],
];

impl<const CASE: usize> Plugin for TellsWords<CASE> {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        Ok(vec![voice("alto", "Alto")])
    }

    fn speak(&self, _: SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
        Ok(Box::new(Timed {
            parts: vec![b"one".to_vec()],
            words: TOLD.get(CASE).map_or_else(Vec::new, |words| words.to_vec()),
        }))
    }
}

fn tells<const CASE: usize>() -> Option<Finding> {
    let host: Host<TellsWords<CASE>> = || TestHost::new(SPEAKS);
    run("reading-aloud", || reading_aloud::words_are_where_they_say(host)).err()
}

#[test]
fn every_way_to_misplace_a_word_is_explained() {
    assert_eq!(tells::<0>(), None);
    explained(tells::<1>(), "told no word", "Reading::words");
    for found in [tells::<2>(), tells::<3>(), tells::<4>(), tells::<5>(), tells::<6>()] {
        explained(found, "that word is never marked", "WordPlaces");
    }
}

#[test]
fn a_services_words_are_found_in_the_text() {
    let mut places = WordPlaces::new("Zoë 🐦 sang the anthem. The well-nigh last don't.");
    assert_eq!(places.find("zoë,"), Some((0, 3)));
    assert_eq!(places.find("the"), Some((11, 14)));
    assert_eq!(places.find("The"), Some((23, 26)));
    assert_eq!(places.find("elsewhere"), None);
    assert_eq!(places.find("well-nigh"), Some((27, 36)));
    assert_eq!(places.find("..."), None);
    assert_eq!(places.find("don't"), Some((42, 47)));
    assert_eq!(places.find("sang"), None);
    let mut timed = WordPlaces::new("one two three");
    assert_eq!(timed.word("one", 50, 90), Some(word(0, 3, 50, 90)));
    assert_eq!(timed.word("two", 40, 95), None);
    assert_eq!(timed.word("three", 90, 95), Some(word(8, 13, 90, 95)));
    let mut far = WordPlaces::new("one two three four five six");
    assert_eq!(far.find("six"), None);
    assert_eq!(far.find("four"), Some((14, 18)));
}
