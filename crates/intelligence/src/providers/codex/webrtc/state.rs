use std::time::{Duration, Instant};

use serde_json::Value;

const TRAIL_SILENCE_FRAMES: u32 = 15;
const TRAIL_MAX: Duration = Duration::from_secs(3);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Words {
    #[default]
    Coming,
    Said,
    Stopped,
}

#[derive(Debug, Default)]
pub(super) struct Answers {
    current: u32,
    asked: bool,
    muted: bool,
    audio_open: bool,
    words: Words,
    ended_at: Option<Instant>,
    trailing_silence: u32,
    pub(super) sent_in_answer: usize,
}

impl Answers {
    const fn begins(&self) -> bool {
        self.asked || (self.current == 0 && !self.muted)
    }

    fn begin(&mut self) {
        self.current += 1;
        self.asked = false;
        self.muted = false;
        self.audio_open = true;
        self.words = Words::Coming;
        self.ended_at = None;
        self.trailing_silence = 0;
        self.sent_in_answer = 0;
    }

    pub(super) fn transcript(&mut self, last: bool) -> Option<u32> {
        if self.words == Words::Stopped && !self.asked {
            return None;
        }
        if self.begins() {
            self.begin();
        }
        if last {
            self.words = Words::Said;
            self.ended_at = Some(Instant::now());
            self.trailing_silence = 0;
        }
        (!self.muted).then_some(self.current)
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
        if self.muted {
            return None;
        }
        if self.audio_open {
            let open = self.words != Words::Said || self.trail_open(voiced, now);
            return open.then_some(self.current);
        }
        if self.asked && voiced {
            self.begin();
            return Some(self.current);
        }
        None
    }

    pub(super) const fn interrupt(&mut self) {
        if self.current > 0 && !self.muted && matches!(self.words, Words::Coming) {
            self.words = Words::Stopped;
        }
        self.muted = true;
        self.asked = false;
        self.audio_open = false;
        self.ended_at = None;
    }

    pub(super) const fn ask(&mut self) {
        self.asked = true;
        self.muted = false;
    }

    pub(super) const fn speaks(&mut self) {
        self.asked = true;
        if self.muted {
            self.muted = false;
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Turns {
    current: u32,
    speaking: bool,
    pub(super) finished: Option<u32>,
}

impl Turns {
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
