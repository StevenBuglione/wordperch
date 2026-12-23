use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{KEPT_MIC_SAMPLES, LATE_MIC_SAMPLES};

const TRAIL_SILENCE_FRAMES: u32 = 15;
const TRAIL_MAX: Duration = Duration::from_secs(3);
const YIELD_GAP: Duration = Duration::from_millis(250);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Words {
    #[default]
    Coming,
    Begun,
    Said,
    Stopped,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Gate {
    #[default]
    Open,
    Asked,
    Muted,
}

#[derive(Debug, Default)]
pub(super) struct Answers {
    current: u32,
    gate: Gate,
    talked_over: Option<Instant>,
    unfinished: bool,
    replied: bool,
    audio_open: bool,
    words: Words,
    ended_at: Option<Instant>,
    trailing_silence: u32,
    pub(super) sent_in_answer: usize,
}

impl Answers {
    const fn begins(&self) -> bool {
        match self.gate {
            Gate::Asked => true,
            Gate::Muted => false,
            Gate::Open => self.current == 0 || (matches!(self.words, Words::Said) && !self.audio_open),
        }
    }

    const fn muted(&self) -> bool {
        matches!(self.gate, Gate::Muted)
    }

    const fn wording(&self) -> bool {
        matches!(self.words, Words::Coming | Words::Begun)
    }

    fn begin(&mut self) {
        self.current += 1;
        self.gate = Gate::Open;
        self.talked_over = None;
        self.replied = true;
        self.audio_open = true;
        self.words = Words::Coming;
        self.ended_at = None;
        self.trailing_silence = 0;
        self.sent_in_answer = 0;
    }

    pub(super) fn transcript(&mut self, last: bool) -> Option<u32> {
        if last && self.unfinished {
            self.unfinished = false;
            if self.muted() || matches!(self.words, Words::Coming | Words::Stopped) {
                return None;
            }
        }
        if self.words == Words::Stopped && self.gate != Gate::Asked {
            return None;
        }
        if self.begins() {
            self.begin();
        }
        if self.words == Words::Coming && !self.muted() {
            self.words = Words::Begun;
        }
        if last {
            self.words = Words::Said;
            self.ended_at = Some(Instant::now());
            self.trailing_silence = 0;
        }
        (!self.muted()).then_some(self.current)
    }

    fn trail_open(&mut self, voiced: bool, now: Instant) -> bool {
        if self
            .ended_at
            .is_some_and(|at| now.saturating_duration_since(at) >= TRAIL_MAX)
        {
            self.audio_open = false;
            return false;
        }
        if voiced {
            self.trailing_silence = 0;
            return true;
        }
        self.trailing_silence += 1;
        if self.trailing_silence >= TRAIL_SILENCE_FRAMES {
            self.audio_open = false;
            return false;
        }
        true
    }

    pub(super) fn audio(&mut self, voiced: bool, now: Instant) -> Option<u32> {
        if self.muted() && !self.resumes(voiced, now) {
            return None;
        }
        if self.audio_open {
            let open = self.words != Words::Said || self.trail_open(voiced, now);
            return open.then_some(self.current);
        }
        if self.begins() && voiced {
            self.begin();
            return Some(self.current);
        }
        None
    }

    fn resumes(&mut self, voiced: bool, now: Instant) -> bool {
        let Some(quiet_since) = self.talked_over.filter(|_| voiced) else {
            return false;
        };
        if now.saturating_duration_since(quiet_since) < YIELD_GAP {
            self.talked_over = Some(now);
            return false;
        }
        self.ask();
        true
    }

    pub(super) const fn talked_over(&mut self, now: Instant) {
        if self.audio_open || (self.wording() && !self.muted() && self.current > 0) {
            self.interrupt();
        }
        if self.muted() {
            self.talked_over = Some(now);
        }
        self.replied = false;
    }

    pub(super) const fn turn_ended(&mut self) {
        if !self.replied {
            self.ask();
        }
    }

    pub(super) const fn interrupt(&mut self) {
        if self.current > 0 && !self.muted() && self.wording() {
            self.words = Words::Stopped;
            self.unfinished = true;
        }
        self.gate = Gate::Muted;
        self.talked_over = None;
        self.audio_open = false;
        self.ended_at = None;
    }

    pub(super) const fn ask(&mut self) {
        self.gate = Gate::Asked;
        self.talked_over = None;
    }
}

#[derive(Debug, Default)]
pub(super) struct Turns {
    current: u32,
    speaking: bool,
    pub(super) finished: Option<u32>,
}

impl Turns {
    pub(super) const fn begins(&self) -> bool {
        !self.speaking
    }

    pub(super) fn heard(&mut self, last: bool) -> u32 {
        if !self.speaking {
            self.current += 1;
        }
        self.speaking = !last;
        if last {
            self.finished = Some(self.current);
        }
        self.current
    }
}

pub(super) fn nested_str<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cursor = value;
    for key in path {
        cursor = cursor.get(*key)?;
    }
    cursor.as_str()
}

pub(super) fn take_utf16(text: &str, units: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find_map(|(at, ch)| {
        used += ch.len_utf16();
        (used > units).then_some(at)
    });
    end.and_then(|at| text.get(..at)).unwrap_or(text)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "clamped PCM sample in [-32767, 32767] fits in i16"
)]
pub(super) fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16
}

pub(super) fn catch_up(microphone: &mut VecDeque<f32>) {
    if microphone.len() > LATE_MIC_SAMPLES {
        microphone.drain(..microphone.len() - KEPT_MIC_SAMPLES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(20);

    fn answering() -> (Answers, Instant) {
        let (mut answers, now) = (Answers::default(), Instant::now());
        answers.talked_over(now);
        answers.turn_ended();
        assert_eq!(answers.audio(true, now), Some(1));
        assert_eq!(answers.transcript(false), Some(1));
        (answers, now)
    }

    #[test]
    fn talking_over_an_answer_drops_its_tail_and_numbers_the_reply_anew() {
        let (mut answers, start) = answering();
        answers.talked_over(start);
        for frame in 1..10 {
            assert_eq!(
                answers.audio(true, start + FRAME * frame),
                None,
                "the old answer's tail"
            );
        }
        assert_eq!(answers.transcript(true), None, "the old answer's own words");
        answers.turn_ended();
        assert_eq!(answers.audio(true, start + FRAME * 11), Some(2));
        assert_eq!(
            (answers.transcript(false), answers.transcript(true)),
            (Some(2), Some(2))
        );
    }

    #[test]
    fn an_answer_that_goes_on_after_a_false_start_is_heard_again() {
        let (mut answers, start) = answering();
        answers.talked_over(start);
        assert_eq!(answers.audio(true, start + FRAME), None);
        assert_eq!(answers.audio(false, start + FRAME * 2), None, "silence begins nothing");
        assert_eq!(answers.audio(true, start + FRAME * 15), Some(2));
    }

    #[test]
    fn a_stopped_answer_stays_stopped_through_its_own_pauses() {
        let (mut answers, start) = answering();
        answers.interrupt();
        assert_eq!(answers.audio(true, start + FRAME * 50), None);
        answers.talked_over(start + FRAME * 60);
        answers.turn_ended();
        assert_eq!(answers.audio(true, start + FRAME * 61), Some(2));
    }

    #[test]
    fn interrupting_again_before_the_reply_keeps_one_number_for_each_reply() {
        let (mut answers, start) = answering();
        answers.talked_over(start);
        answers.talked_over(start + FRAME);
        assert_eq!(answers.audio(true, start + FRAME * 2), None);
        answers.turn_ended();
        assert_eq!(answers.audio(true, start + FRAME * 3), Some(2));
        answers.talked_over(start + FRAME * 4);
        answers.turn_ended();
        assert_eq!(answers.audio(true, start + FRAME * 5), Some(3));
    }

    #[test]
    fn words_of_the_old_answer_that_end_after_the_question_are_not_the_reply() {
        let (mut answers, start) = answering();
        answers.talked_over(start);
        answers.turn_ended();
        assert_eq!(answers.transcript(true), None);
        assert_eq!(answers.audio(true, start + FRAME), Some(2));
        assert_eq!(
            (answers.transcript(false), answers.transcript(true)),
            (Some(2), Some(2))
        );
    }

    #[test]
    fn a_question_written_down_late_does_not_split_its_answer() {
        let (mut answers, now) = (Answers::default(), Instant::now());
        answers.talked_over(now);
        assert_eq!(answers.audio(true, now), Some(1));
        answers.turn_ended();
        assert_eq!(answers.transcript(false), Some(1));
        assert_eq!(answers.transcript(true), Some(1));
    }

    #[test]
    fn a_late_microphone_catches_up_and_a_second_of_silence_drops_no_words() {
        let words = std::iter::repeat_n(0.5, 9_600);
        let mut microphone: VecDeque<f32> = words.chain(std::iter::repeat_n(0.0, 24_000)).collect();
        catch_up(&mut microphone);
        assert_eq!(microphone.len(), 33_600, "muting sends a second of silence at once");
        microphone.extend(std::iter::repeat_n(0.25, 24_000));
        catch_up(&mut microphone);
        assert_eq!(microphone.len(), KEPT_MIC_SAMPLES);
        assert!(
            microphone.iter().all(|sample| (sample - 0.25).abs() < f32::EPSILON),
            "the newest sound"
        );
    }
}
