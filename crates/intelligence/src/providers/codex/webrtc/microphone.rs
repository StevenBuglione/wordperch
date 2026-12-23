use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use super::{FRAME_SAMPLES, SAMPLE_RATE};

const SAMPLES_A_MILLISECOND: usize = 24;
const USUAL_WAIT: usize = 40 * SAMPLES_A_MILLISECOND;
const LARGEST_DELIVERY: usize = 100 * SAMPLES_A_MILLISECOND;
const SLACK: usize = 20 * SAMPLES_A_MILLISECOND;
const HOLD_FRAMES: usize = 2;
const MOST_WAITING: usize = 10_000 * SAMPLES_A_MILLISECOND;
const BLOCK: usize = 10 * SAMPLES_A_MILLISECOND;
const QUIET: f32 = 0.005;
const PAUSE: usize = 100 * SAMPLES_A_MILLISECOND;
const SHORTEST_CUT: usize = 60 * SAMPLES_A_MILLISECOND;
const LAGS: RangeInclusive<usize> = 10 * SAMPLES_A_MILLISECOND..=20 * SAMPLES_A_MILLISECOND;
const FAR_BEHIND: usize = 400 * SAMPLES_A_MILLISECOND;
const LAGS_FAR_BEHIND: RangeInclusive<usize> = 16 * SAMPLES_A_MILLISECOND..=28 * SAMPLES_A_MILLISECOND;
const FRAME_TIME: Duration = Duration::from_millis(20);
const MOST_FRAMES_AT_ONCE: u64 = 5;

pub(super) type Frame = [f32; FRAME_SAMPLES];

#[derive(Debug, Default)]
pub(super) struct Microphone {
    waiting: VecDeque<f32>,
    delivery: usize,
    held: usize,
    flowing: bool,
    longest: usize,
}

impl Microphone {
    pub(super) fn hear(&mut self, pcm: &[u8]) {
        let samples = pcm.as_chunks::<2>().0.iter();
        self.waiting
            .extend(samples.map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32_768.0));
        self.delivery = (pcm.len() / 2).min(LARGEST_DELIVERY);
        let over = self.waiting.len().saturating_sub(MOST_WAITING);
        self.waiting.drain(..over);
        self.longest = self.longest.max(self.waiting.len());
    }

    pub(super) fn longest(&self) -> Duration {
        lasting(self.longest)
    }

    fn surplus(&self) -> usize {
        self.waiting.len().saturating_sub(USUAL_WAIT + self.delivery)
    }

    fn late(&self) -> bool {
        self.surplus() > SLACK
    }

    pub(super) fn frame(&mut self) -> Frame {
        let mut frame = [0.0; FRAME_SAMPLES];
        if self.waiting.is_empty() {
            (self.flowing, self.held) = (false, 0);
            return frame;
        }
        if !self.flowing {
            self.held += 1;
            self.flowing = self.held > HOLD_FRAMES || self.late();
            if !self.flowing {
                return frame;
            }
        }
        if self.late() {
            self.drop_silence();
        }
        if self.late()
            && let Some(lag) = self.repeats()
        {
            self.shorten(&mut frame, lag);
            return frame;
        }
        let ready = self.waiting.len().min(FRAME_SAMPLES);
        for (slot, sample) in frame.iter_mut().zip(self.waiting.drain(..ready)) {
            *slot = sample;
        }
        frame
    }

    fn drop_silence(&mut self) {
        let mut surplus = self.surplus();
        let mut kept = VecDeque::with_capacity(self.waiting.len());
        let mut quiet: Vec<f32> = Vec::new();
        for block in self.waiting.make_contiguous().chunks(BLOCK) {
            if block.iter().all(|sample| sample.abs() < QUIET) {
                quiet.extend_from_slice(block);
            } else {
                surplus -= cut(&mut quiet, surplus);
                kept.extend(quiet.drain(..));
                kept.extend(block);
            }
        }
        cut(&mut quiet, surplus);
        kept.extend(quiet);
        self.waiting = kept;
    }

    fn repeats(&mut self) -> Option<usize> {
        let lags = if self.surplus() > FAR_BEHIND {
            LAGS_FAR_BEHIND
        } else {
            LAGS
        };
        let sound = self.waiting.make_contiguous();
        let here = sound.get(..FRAME_SAMPLES)?;
        let mut best = None;
        for lag in lags.step_by(2) {
            let ahead = sound.get(lag..lag + FRAME_SAMPLES)?;
            let alike = alike(here, ahead);
            if best.is_none_or(|(_, most)| alike >= most) {
                best = Some((lag, alike));
            }
        }
        best.map(|(lag, _)| lag)
    }

    fn shorten(&mut self, frame: &mut Frame, lag: usize) {
        let sound = self.waiting.make_contiguous();
        let mut share = 0.0;
        for (slot, (here, ahead)) in frame.iter_mut().zip(sound.iter().zip(sound.iter().skip(lag))) {
            share += FADE_STEP;
            *slot = here.mul_add(1.0 - share, ahead * share);
        }
        self.waiting.drain(..FRAME_SAMPLES + lag);
    }
}

const FADE_STEP: f32 = 1.0 / 480.0;

fn cut(quiet: &mut Vec<f32>, surplus: usize) -> usize {
    let spare = quiet.len().saturating_sub(PAUSE).min(surplus);
    if spare < SHORTEST_CUT {
        return 0;
    }
    quiet.drain(PAUSE / 2..PAUSE / 2 + spare);
    spare
}

fn alike(here: &[f32], ahead: &[f32]) -> f32 {
    let (mut both, mut power) = (0.0, 1.0e-6);
    for (here, ahead) in here.iter().zip(ahead) {
        both = here.mul_add(*ahead, both);
        power = ahead.mul_add(*ahead, power);
    }
    both / power.sqrt()
}

fn lasting(samples: usize) -> Duration {
    let samples = u32::try_from(samples).unwrap_or(u32::MAX);
    Duration::from_secs(1) * samples / SAMPLE_RATE.unsigned_abs()
}

#[derive(Debug, Default)]
pub(super) struct Beat {
    began: Option<Instant>,
    sent: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Due {
    pub(super) skipped: u64,
    pub(super) frames: u64,
}

impl Beat {
    pub(super) fn due(&mut self, now: Instant) -> Due {
        let began = *self.began.get_or_insert(now);
        let passed = now.saturating_duration_since(began) + FRAME_TIME / 2;
        let beats = u64::try_from(passed.as_millis() / FRAME_TIME.as_millis()).unwrap_or(u64::MAX);
        let owed = beats.saturating_add(1).saturating_sub(self.sent);
        let frames = if owed > MOST_FRAMES_AT_ONCE { 1 } else { owed };
        self.sent += owed;
        Due {
            skipped: owed - frames,
            frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const MILLISECOND: usize = SAMPLES_A_MILLISECOND;
    const FRAME_MS: usize = 20;
    const PITCHES: [f32; 15] = [
        300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1_000.0, 1_100.0, 1_200.0, 1_300.0, 1_400.0, 1_500.0, 1_600.0,
        1_700.0,
    ];

    fn count(samples: usize) -> f32 {
        f32::from(u16::try_from(samples).unwrap())
    }

    fn word(pitch: f32) -> impl Iterator<Item = f32> {
        let said = (0..160 * MILLISECOND).map(move |at| 0.4 * (TAU * pitch * count(at) / 24_000.0).sin());
        said.chain(std::iter::repeat_n(0.0, 40 * MILLISECOND))
    }

    fn sentence() -> impl Iterator<Item = f32> {
        PITCHES.into_iter().flat_map(word)
    }

    fn pcm(sound: &[f32]) -> Vec<u8> {
        let samples = sound.iter().map(|sample| super::super::state::to_i16(*sample));
        samples.flat_map(i16::to_le_bytes).collect()
    }

    struct Call {
        late: Vec<usize>,
        sent: Vec<f32>,
    }

    fn call(sound: &[f32], delivery: usize, gone: std::ops::Range<usize>) -> Call {
        let mut microphone = Microphone::default();
        let (mut arrived, mut late, mut sent) = (0, Vec::new(), Vec::new());
        for now in (0..sound.len() / MILLISECOND).step_by(FRAME_MS) {
            while (arrived + 1) * delivery <= now && !gone.contains(&now) {
                let samples = delivery * MILLISECOND;
                microphone.hear(&pcm(&sound[arrived * samples..(arrived + 1) * samples]));
                arrived += 1;
            }
            sent.extend(microphone.frame());
            late.push(now - arrived * delivery + microphone.waiting.len() / MILLISECOND);
        }
        Call { late, sent }
    }

    fn strength(frame: &Frame, pitch: f32) -> f32 {
        let (mut along, mut across) = (0.0, 0.0);
        for (at, sample) in frame.iter().enumerate() {
            let turned = TAU * pitch * count(at) / 24_000.0;
            along = turned.cos().mul_add(*sample, along);
            across = turned.sin().mul_add(*sample, across);
        }
        f32::hypot(along, across)
    }

    fn loudest(frame: &Frame) -> Option<f32> {
        let strengths = PITCHES.map(|pitch| (pitch, strength(frame, pitch)));
        let loudest = strengths.into_iter().max_by(|(_, a), (_, b)| a.total_cmp(b));
        loudest.filter(|(_, strength)| *strength > 40.0).map(|(pitch, _)| pitch)
    }

    fn words(sound: &[f32]) -> Vec<f32> {
        let mut heard: Vec<(f32, usize)> = Vec::new();
        for pitch in sound.as_chunks::<FRAME_SAMPLES>().0.iter().filter_map(loudest) {
            match heard.last_mut().filter(|(last, _)| last.total_cmp(&pitch).is_eq()) {
                Some((_, frames)) => *frames += 1,
                None => heard.push((pitch, 1)),
            }
        }
        let heard = heard.into_iter().filter(|(_, frames)| *frames > 1);
        heard.map(|(pitch, _)| pitch).collect()
    }

    fn talking() -> Vec<f32> {
        std::iter::repeat_with(sentence).take(6).flatten().collect()
    }

    #[test]
    fn the_usual_wait_is_short_whatever_a_phone_sends_at_a_time() {
        for (delivery, most) in [(20, 80), (40, 100), (100, 160)] {
            let call = call(&talking(), delivery, 0..0);
            assert!(call.late.iter().skip(20).all(|late| *late <= most), "{:?}", call.late);
            assert_eq!(words(&call.sent)[..15], PITCHES);
        }
    }

    #[test]
    fn a_late_burst_of_words_is_caught_up_with_and_every_word_is_heard() {
        for (gone, within) in [(100, 500), (500, 1_000), (3_000, 4_000)] {
            let back = 3_000 + gone;
            let call = call(&talking(), 100, 3_000..back);
            let after = (back + within) / FRAME_MS;
            assert!(
                call.late[after..].iter().all(|late| *late <= 160),
                "{gone}: {:?}",
                call.late
            );
            let heard = words(&call.sent);
            assert!(heard.len() > 60, "{gone}: {heard:?}");
            assert!(
                heard
                    .iter()
                    .zip(PITCHES.iter().cycle())
                    .all(|(heard, said)| heard.total_cmp(said).is_eq()),
                "{gone}: {heard:?}"
            );
        }
    }

    #[test]
    fn silence_that_waits_is_dropped_first_and_words_keep_their_length() {
        let mut microphone = Microphone::default();
        let quiet = std::iter::repeat_n(0.0, 1_000 * MILLISECOND);
        let sound: Vec<f32> = quiet.chain(word(900.0).take(60 * MILLISECOND)).collect();
        microphone.hear(&pcm(&sound));
        let sent: Vec<f32> = std::iter::repeat_with(|| microphone.frame())
            .take(8)
            .flatten()
            .collect();
        assert_eq!(
            sent[..100 * MILLISECOND],
            [0.0; 100 * MILLISECOND],
            "a pause stays a pause"
        );
        assert_eq!(pcm(&sent[100 * MILLISECOND..]), pcm(&sound[1_000 * MILLISECOND..]));
        assert_eq!(microphone.longest(), Duration::from_millis(1_060));
        assert!(microphone.waiting.is_empty());
    }

    #[test]
    fn missed_beats_are_sent_together_and_a_long_stop_moves_the_clock() {
        let (mut beat, start) = (Beat::default(), Instant::now());
        let mut due = |ms| {
            let due = beat.due(start + Duration::from_millis(ms));
            (due.skipped, due.frames)
        };
        assert_eq!([due(0), due(21), due(39), due(60)], [(0, 1); 4]);
        assert_eq!(due(61), (0, 0));
        assert_eq!(due(141), (0, 4));
        assert_eq!(due(1_140), (49, 1));
        assert_eq!(due(1_160), (0, 1));
    }
}
