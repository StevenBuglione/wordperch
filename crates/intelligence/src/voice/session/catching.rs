use std::time::{Duration, Instant};

use wordperch_harness_api::{Output, WorkState};

const LOUD: i64 = 600;
const ENOUGH: Duration = Duration::from_millis(400);
const APART: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(8);
const ECHO: Duration = Duration::from_millis(500);
const BYTES_A_SECOND: u32 = 48_000;

#[derive(Debug, Default)]
pub(super) struct Catching {
    live: bool,
    spoke: Duration,
    last: Option<Instant>,
    playing: Option<Instant>,
    working: bool,
}

fn lasts(bytes: usize) -> Duration {
    Duration::from_secs(1) * u32::try_from(bytes).unwrap_or(u32::MAX) / BYTES_A_SECOND
}

fn loud(pcm: &[u8]) -> bool {
    let (samples, _) = pcm.as_chunks::<2>();
    let power: i64 = samples
        .iter()
        .map(|pair| i64::from(i16::from_le_bytes(*pair)).pow(2))
        .sum();
    let count = i64::try_from(samples.len()).unwrap_or(i64::MAX);
    count > 0 && power / count >= LOUD * LOUD
}

impl Catching {
    pub(super) fn new(live: bool) -> Self {
        Self {
            live,
            ..Self::default()
        }
    }

    pub(super) fn sent(&mut self, pcm: &[u8], now: Instant) {
        let playing = self.playing.is_some_and(|until| now < until);
        if !self.live || self.working || playing || !loud(pcm) {
            return;
        }
        let apart = self.last.is_none_or(|last| now.saturating_duration_since(last) > APART);
        if apart && self.spoke < ENOUGH {
            self.spoke = Duration::ZERO;
        }
        self.spoke += lasts(pcm.len());
        self.last = Some(now);
    }

    pub(super) fn told(&mut self, output: &Output, now: Instant) {
        match output {
            Output::Heard { .. } | Output::Answer { .. } | Output::Called { .. } | Output::Proposed { .. } => {
                self.moves();
            }
            Output::Work { state, .. } => {
                self.working = *state == WorkState::Started;
                self.moves();
            }
            Output::Audio { pcm, .. } => {
                let from = self.playing.filter(|until| *until > now).unwrap_or(now + ECHO);
                self.playing = Some(from + lasts(pcm.len()));
                self.moves();
            }
            Output::Write(_)
            | Output::CloseInput
            | Output::Started(_)
            | Output::Reference(_)
            | Output::Reasoning { .. }
            | Output::UsedTool(_)
            | Output::Usage(_)
            | Output::Ended(_)
            | Output::Account(_)
            | Output::Models(_)
            | Output::Question(_) => {}
        }
    }

    pub(super) fn moves(&mut self) {
        self.spoke = Duration::ZERO;
        self.last = None;
    }

    pub(super) const fn silenced(&mut self) {
        self.playing = None;
    }

    pub(super) fn wakes(&self, now: Instant) -> Option<Duration> {
        let last = self.last.filter(|_| self.spoke >= ENOUGH)?;
        Some((last + PATIENCE).saturating_duration_since(now))
    }

    pub(super) fn missed(&mut self, now: Instant) -> bool {
        let missed = self.wakes(now).is_some_and(|wait| wait.is_zero());
        if missed {
            self.moves();
        }
        missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECE: Duration = Duration::from_millis(100);

    fn piece(level: i16) -> Vec<u8> {
        level.to_le_bytes().repeat(2_400)
    }

    fn speaks(catching: &mut Catching, from: Instant, pieces: u32) -> Instant {
        for at in 0..pieces {
            catching.sent(&piece(3_000), from + PIECE * at);
        }
        from + PIECE * (pieces - 1)
    }

    fn heard() -> Output {
        Output::Heard {
            turn: 1,
            text: String::new(),
            last: false,
        }
    }

    #[test]
    fn words_that_nothing_comes_of_are_missed_once() {
        let start = Instant::now();
        let mut catching = Catching::new(true);
        let last = speaks(&mut catching, start, 10);
        catching.sent(&piece(40), last + PIECE);
        assert_eq!(catching.wakes(last), Some(PATIENCE));
        assert!(!catching.missed(last + PATIENCE.saturating_sub(PIECE)));
        assert!(catching.missed(last + PATIENCE));
        assert!(!catching.missed(last + PATIENCE * 2));
        let again = speaks(&mut catching, last + PATIENCE * 2, 10);
        assert!(catching.missed(again + PATIENCE));
    }

    #[test]
    fn a_turn_an_answer_or_work_means_the_words_were_caught() {
        let start = Instant::now();
        let answer = Output::Answer {
            answer: 1,
            text: "By the river.".into(),
            last: true,
        };
        for output in [heard(), answer] {
            let mut catching = Catching::new(true);
            let last = speaks(&mut catching, start, 10);
            catching.told(&output, last + PIECE);
            assert_eq!(catching.wakes(last + PIECE), None, "{output:?}");
        }
    }

    #[test]
    fn quiet_short_and_scattered_sounds_are_not_words() {
        let start = Instant::now();
        let mut catching = Catching::new(true);
        for at in 0..100 {
            catching.sent(&piece(300), start + PIECE * at);
        }
        for at in 0..20 {
            catching.sent(&piece(9_000), start + Duration::from_secs(3) * at);
        }
        assert_eq!(catching.wakes(start), None);
        let mut waits = Catching::new(false);
        speaks(&mut waits, start, 10);
        assert_eq!(waits.wakes(start), None, "a listening window has its own end");
    }

    #[test]
    fn the_answers_own_sound_is_not_the_reader() {
        let start = Instant::now();
        let mut catching = Catching::new(true);
        let second = Output::Audio {
            answer: 1,
            pcm: vec![0; 48_000],
        };
        catching.told(&second, start);
        catching.told(&second, start);
        speaks(&mut catching, start, 20);
        assert_eq!(catching.wakes(start), None);
        let after = start + Duration::from_millis(2_600);
        speaks(&mut catching, after, 10);
        assert!(catching.wakes(after).is_some());
        catching.told(&second, after);
        catching.silenced();
        speaks(&mut catching, after, 10);
        assert!(catching.wakes(after).is_some(), "a stopped answer is no longer heard");
    }
}
