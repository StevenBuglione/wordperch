use std::collections::VecDeque;

use wordperch_speech_api::{Audio, Word as Heard};

use super::places::{Place, can_follow, index};
use super::sound::Sound;
use crate::bindings::speech_times::exports::wordperch::plugin::speech_times::Word;

const ROUNDING: u64 = 100;

#[derive(Debug)]
pub(super) struct Times {
    text: Vec<char>,
    sound: Sound,
    waiting: VecDeque<Word>,
    last: Option<Place>,
    left_out: usize,
}

impl Times {
    pub(super) fn new(text: &str, audio: Audio) -> Option<Self> {
        let sound = Sound::new(audio);
        sound.is_measured().then(|| Self {
            text: text.chars().collect(),
            sound,
            waiting: VecDeque::new(),
            last: None,
            left_out: 0,
        })
    }

    pub(super) fn tell(&mut self, words: Vec<Word>) {
        for word in words {
            let place = Place {
                start: word.start,
                end: word.end,
                from_ms: word.from_ms,
                to_ms: word.to_ms,
            };
            if can_follow(&self.text, self.last, place) {
                self.last = Some(place);
                self.waiting.push_back(word);
            } else {
                self.left_out += 1;
            }
        }
    }

    pub(super) fn hear(&mut self, part: &[u8]) {
        self.sound.hear(part);
    }

    fn units(&self, at: u32) -> u32 {
        let before = self.text.iter().take(index(at));
        u32::try_from(before.map(|letter| letter.len_utf16()).sum::<usize>()).unwrap_or(u32::MAX)
    }

    fn heard(&self, word: Word) -> Heard {
        let length = u32::try_from(self.sound.millis()).unwrap_or(u32::MAX);
        Heard {
            start: self.units(word.start),
            end: self.units(word.end),
            from_ms: word.from_ms,
            to_ms: word.to_ms.min(length),
        }
    }

    pub(super) fn ready(&mut self) -> Vec<Heard> {
        let length = self.sound.millis();
        let mut out = Vec::new();
        while let Some(word) = self.waiting.pop_front_if(|word| u64::from(word.to_ms) <= length) {
            out.push(self.heard(word));
        }
        out
    }

    pub(super) fn end(&mut self) -> Vec<Heard> {
        let length = self.sound.millis();
        let mut out = Vec::new();
        for word in std::mem::take(&mut self.waiting) {
            if u64::from(word.from_ms) < length && u64::from(word.to_ms) <= length + ROUNDING {
                out.push(self.heard(word));
            } else {
                self.left_out += 1;
            }
        }
        out
    }

    pub(super) const fn left_out(&self) -> usize {
        self.left_out
    }
}

#[cfg(test)]
mod tests {
    use wordperch_speech_api::contract::silence;

    use super::*;

    const TEXT: &str = "Zoë 🐦 sang. Then she well-nigh slept.";

    const fn word(start: u32, end: u32, from_ms: u32, to_ms: u32) -> Word {
        Word {
            start,
            end,
            from_ms,
            to_ms,
        }
    }

    fn told(text: &str, words: &[Word]) -> (Vec<(String, u32, u32)>, usize) {
        let mut times = Times::new(text, Audio::Mp3).unwrap();
        times.tell(words.to_vec());
        times.hear(&silence(40));
        let mut out = times.ready();
        out.extend(times.end());
        let units: Vec<u16> = text.encode_utf16().collect();
        let shown = out.iter().map(|word| {
            let range = index(word.start)..index(word.end);
            (String::from_utf16(&units[range]).unwrap(), word.from_ms, word.to_ms)
        });
        (shown.collect(), times.left_out())
    }

    fn kept(text: &str, words: &[Word]) -> Vec<String> {
        told(text, words).0.into_iter().map(|(word, ..)| word).collect()
    }

    #[test]
    fn a_word_is_named_in_the_units_a_reader_counts_in() {
        let words = [word(0, 3, 0, 200), word(6, 10, 200, 480), word(12, 16, 500, 700)];
        assert_eq!(kept(TEXT, &words), ["Zoë", "sang", "Then"]);
        assert_eq!(
            kept(TEXT, &[word(21, 25, 0, 90), word(26, 30, 90, 200)]),
            ["well", "nigh"]
        );
    }

    #[test]
    fn a_word_it_cannot_rely_on_is_left_out_and_the_rest_stay() {
        let good = word(6, 10, 200, 480);
        for bad in [
            word(3, 3, 210, 220),
            word(9, 5, 210, 220),
            word(1, 3, 210, 220),
            word(12, 14, 210, 220),
            word(10, 12, 210, 220),
            word(12, 900, 210, 220),
            word(900, 904, 210, 220),
            word(6, 10, 210, 480),
            word(0, 3, 210, 480),
            word(12, 16, 100, 700),
            word(12, 16, 700, 600),
            word(u32::MAX - 1, u32::MAX, 700, 800),
        ] {
            assert_eq!(
                told(TEXT, &[good, bad]),
                (vec![("sang".to_owned(), 200, 480)], 1),
                "{bad:?}"
            );
            let after = word(17, 20, 720, 800);
            assert_eq!(kept(TEXT, &[good, bad, after]), ["sang", "she"], "{bad:?}");
        }
    }

    #[test]
    fn a_word_beyond_the_sound_is_left_out() {
        let words = [word(0, 3, 900, 1040), word(6, 10, 1000, 1100), word(12, 16, 1040, 1300)];
        let (kept, left_out) = told(TEXT, &words);
        assert_eq!(kept, [("Zoë".to_owned(), 900, 1040), ("sang".to_owned(), 1000, 1044)]);
        assert_eq!(left_out, 1);
        assert_eq!(told(TEXT, &[word(0, 3, 1045, 1050)]).1, 1);
    }

    #[test]
    fn a_word_waits_for_its_sound() {
        let mut times = Times::new(TEXT, Audio::Mp3).unwrap();
        times.tell(vec![word(0, 3, 0, 200), word(6, 10, 200, 480)]);
        assert_eq!(times.ready(), []);
        times.hear(&silence(8));
        assert_eq!(times.ready().len(), 1);
        times.hear(&silence(8));
        assert_eq!(times.ready(), []);
        times.hear(&silence(3));
        assert_eq!(times.ready().len(), 1);
        assert_eq!((times.end(), times.left_out()), (Vec::new(), 0));
    }

    #[test]
    fn a_language_written_without_spaces_keeps_its_words() {
        let words = [word(0, 2, 0, 200), word(2, 3, 200, 300), word(3, 5, 300, 480)];
        assert_eq!(kept("小鸟在唱歌。", &words), ["小鸟", "在", "唱歌"]);
        assert_eq!(kept("она пела", &[word(1, 3, 0, 100)]), Vec::<String>::new());
    }

    #[test]
    fn a_format_that_cannot_be_measured_has_no_times() {
        assert!(Times::new(TEXT, Audio::Flac).is_none());
    }
}
