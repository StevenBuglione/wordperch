use super::{Bench, FIRST, Reply, TEXT};
use crate::{Reading, Word};

const FRAME: usize = 417;
pub const WORDS: [(&str, u32, u32); 7] = [
    ("Mara", 0, 240),
    ("left", 240, 480),
    ("the", 480, 600),
    ("key", 600, 900),
    ("beside", 900, 1240),
    ("the", 1240, 1360),
    ("river", 1360, 1800),
];

pub fn silence(frames: usize) -> Vec<u8> {
    let mut frame = vec![0xFF, 0xFB, 0x90, 0x00];
    frame.resize(FRAME, 0);
    frame.repeat(frames)
}

fn spoken(words: &[Word]) -> Vec<(String, u32, u32)> {
    let units: Vec<u16> = TEXT.encode_utf16().collect();
    let place = |at: u32| usize::try_from(at).unwrap_or(usize::MAX);
    let word = |word: &Word| {
        units
            .get(place(word.start)..place(word.end))
            .map(String::from_utf16_lossy)
    };
    words
        .iter()
        .map(|one| (word(one).unwrap_or_default(), one.from_ms, one.to_ms))
        .collect()
}

fn expected(words: &[(&str, u32, u32)]) -> Vec<(String, u32, u32)> {
    words
        .iter()
        .map(|(word, from, to)| ((*word).to_owned(), *from, *to))
        .collect()
}

async fn rest(reading: &mut dyn Reading) -> Vec<Word> {
    let mut words = Vec::new();
    while reading.next().await.expect("more of the reading").is_some() {
        words.extend(reading.words());
    }
    words.extend(reading.words());
    words
}

pub async fn word_times_arrive_with_the_audio(bench: Bench) {
    assert!(bench.speaker.word_times());
    bench.service.replies(Reply::Timed);
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    assert!(reading.word_times());
    let first = reading.next().await.expect("audio").expect("a first part");
    assert_eq!(first, silence(40));
    let (early, late) = WORDS.split_at(4);
    assert_eq!(
        spoken(&reading.words()),
        expected(early),
        "before the service has finished"
    );
    assert_eq!(reading.words(), Vec::new(), "each word is told once");
    bench.service.finishes();
    assert_eq!(spoken(&rest(&mut *reading).await), expected(late));
}

pub async fn a_word_past_the_sound_is_never_told(bench: Bench) {
    bench.service.replies(Reply::Late);
    bench.service.finishes();
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    let (heard, _) = WORDS.split_at(6);
    assert_eq!(spoken(&rest(&mut *reading).await), expected(heard));
}

pub async fn a_voice_without_times_says_so(bench: Bench) {
    bench.service.replies(Reply::Audio);
    bench.service.finishes();
    let mut reading = bench.speaks(TEXT).await.expect("a reading");
    assert!(!reading.word_times());
    assert_eq!(reading.next().await, Ok(Some(FIRST.to_vec())));
    assert_eq!(rest(&mut *reading).await, Vec::new());
}
