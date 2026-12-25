use wordperch_speech_api::Audio;

const FRAME_BITS: [[u64; 14]; 2] = [
    [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];
const AAC_RATES: [u64; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8000, 7350,
];
const OPUS_RATE: u64 = 48_000;
const MICROS: u64 = 1_000_000;
const LONGEST_WAV: u64 = 0x7FFF_0000;

#[derive(Debug, Clone, Copy)]
enum Chunk {
    Riff,
    Head { bytes_a_second: Option<u64> },
    Sound { bytes_a_second: u64, left: u64, heard: u64 },
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Mp3,
    Aac,
    Wav(Chunk),
    Ogg(Option<(u64, u64)>),
    Unmeasured,
}

#[derive(Debug)]
pub(super) struct Sound {
    kind: Kind,
    rest: Vec<u8>,
    skip: u64,
    micros: u64,
}

enum Step {
    More,
    Past(u64),
}

fn count(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

fn byte(bytes: &[u8], at: usize) -> Option<u64> {
    bytes.get(at).copied().map(u64::from)
}

fn little(bytes: &[u8], at: usize, count: usize) -> Option<u64> {
    let taken = bytes.get(at..at.checked_add(count)?)?;
    Some(taken.iter().rev().fold(0, |sum, one| (sum << 8) | u64::from(*one)))
}

fn mp3_frame(header: &[u8]) -> Option<(u64, u64)> {
    let (second, third) = (byte(header, 1)?, byte(header, 2)?);
    if byte(header, 0)? != 0xFF || second & 0xE0 != 0xE0 || second & 0x06 != 0x02 {
        return None;
    }
    let (slower, halves) = match second >> 3 & 3 {
        0 => (1, 4),
        2 => (1, 2),
        3 => (0, 1),
        _ => return None,
    };
    let bits = usize::try_from(third >> 4).ok()?.checked_sub(1)?;
    let kilobits = *FRAME_BITS.get(slower)?.get(bits)?;
    let rate = [44_100, 48_000, 32_000].get(usize::try_from(third >> 2 & 3).ok()?)? / halves;
    let samples = if slower == 0 { 1152 } else { 576 };
    let length = samples / 8 * kilobits * 1000 / rate + (third >> 1 & 1);
    Some((length, samples * MICROS / rate))
}

fn mp3(rest: &[u8], micros: &mut u64) -> Step {
    if rest.starts_with(b"ID3") {
        let size = (6..10).try_fold(0, |sum, at| byte(rest, at).map(|one| (sum << 7) | (one & 0x7F)));
        return size.map_or(Step::More, |size| Step::Past(size + 10));
    }
    if rest.len() < 4 {
        return Step::More;
    }
    mp3_frame(rest).map_or(Step::Past(1), |(length, lasts)| {
        *micros += lasts;
        Step::Past(length)
    })
}

fn aac_frame(header: &[u8]) -> Option<(u64, u64)> {
    let (second, third) = (byte(header, 1)?, byte(header, 2)?);
    if byte(header, 0)? != 0xFF || second & 0xF6 != 0xF0 {
        return None;
    }
    let rate = *AAC_RATES.get(usize::try_from(third >> 2 & 15).ok()?)?;
    let length = ((byte(header, 3)? & 3) << 11) | (byte(header, 4)? << 3) | (byte(header, 5)? >> 5);
    let blocks = (byte(header, 6)? & 3) + 1;
    (length >= 7).then_some((length, blocks * 1024 * MICROS / rate))
}

fn aac(rest: &[u8], micros: &mut u64) -> Step {
    if rest.len() < 7 {
        return Step::More;
    }
    aac_frame(rest).map_or(Step::Past(1), |(length, lasts)| {
        *micros += lasts;
        Step::Past(length)
    })
}

fn wav(rest: &[u8], chunk: &mut Chunk, micros: &mut u64) -> Step {
    match *chunk {
        Chunk::Riff => {
            if rest.len() < 12 {
                return Step::More;
            }
            *chunk = Chunk::Head { bytes_a_second: None };
            Step::Past(12)
        }
        Chunk::Head { bytes_a_second } => {
            let (Some(name), Some(size)) = (rest.get(..4), little(rest, 4, 4)) else {
                return Step::More;
            };
            if name == b"fmt " {
                let Some(rate) = little(rest, 16, 4) else {
                    return Step::More;
                };
                *chunk = Chunk::Head {
                    bytes_a_second: Some(rate).filter(|rate| *rate > 0),
                };
            }
            if name != b"data" {
                return Step::Past(8 + size + (size & 1));
            }
            if let Some(bytes_a_second) = bytes_a_second {
                let known = 1..=LONGEST_WAV;
                let left = if known.contains(&size) { size } else { u64::MAX };
                *chunk = Chunk::Sound {
                    bytes_a_second,
                    left,
                    heard: 0,
                };
            }
            Step::Past(8)
        }
        Chunk::Sound {
            bytes_a_second,
            left,
            heard,
        } => {
            let bytes = count(rest);
            let heard = heard + bytes.min(left);
            *micros = heard * MICROS / bytes_a_second;
            *chunk = Chunk::Sound {
                bytes_a_second,
                left: left.saturating_sub(bytes),
                heard,
            };
            Step::Past(bytes)
        }
    }
}

fn ogg(rest: &[u8], stream: &mut Option<(u64, u64)>, micros: &mut u64) -> Step {
    if rest.len() < 27 {
        return Step::More;
    }
    if !rest.starts_with(b"OggS") {
        return Step::Past(1);
    }
    let segments = usize::from(rest.get(26).copied().unwrap_or(0));
    let Some(table) = rest.get(27..27 + segments) else {
        return Step::More;
    };
    let (head, body) = (27 + segments, table.iter().map(|one| u64::from(*one)).sum::<u64>());
    if stream.is_none() {
        let start = rest.get(head..).unwrap_or_default();
        if count(start) < body.min(16) {
            return Step::More;
        }
        *stream = if start.starts_with(b"OpusHead") {
            little(start, 10, 2).map(|skipped| (OPUS_RATE, skipped))
        } else if start.starts_with(b"\x01vorbis") {
            little(start, 12, 4).filter(|rate| *rate > 0).map(|rate| (rate, 0))
        } else {
            None
        };
    }
    if let (Some((rate, skipped)), Some(place)) = (*stream, little(rest, 6, 8))
        && place != u64::MAX
    {
        *micros = (*micros).max(place.saturating_sub(skipped).saturating_mul(MICROS) / rate);
    }
    Step::Past(u64::try_from(head).unwrap_or(0) + body)
}

impl Sound {
    pub(super) const fn new(audio: Audio) -> Self {
        Self {
            kind: match audio {
                Audio::Mp3 => Kind::Mp3,
                Audio::Aac => Kind::Aac,
                Audio::Wav => Kind::Wav(Chunk::Riff),
                Audio::Ogg => Kind::Ogg(None),
                Audio::Flac => Kind::Unmeasured,
            },
            rest: Vec::new(),
            skip: 0,
            micros: 0,
        }
    }

    pub(super) const fn is_measured(&self) -> bool {
        !matches!(self.kind, Kind::Unmeasured)
    }

    pub(super) const fn millis(&self) -> u64 {
        self.micros / 1000
    }

    pub(super) fn hear(&mut self, part: &[u8]) {
        let mut held = std::mem::take(&mut self.rest);
        held.extend_from_slice(part);
        let mut left = held.as_slice();
        while !left.is_empty() {
            let skipped = usize::try_from(self.skip).unwrap_or(usize::MAX).min(left.len());
            if skipped > 0 {
                self.skip -= u64::try_from(skipped).unwrap_or(self.skip);
                left = left.get(skipped..).unwrap_or_default();
                continue;
            }
            match self.kind.step(left, &mut self.micros) {
                Step::More => break,
                Step::Past(bytes) => self.skip = bytes,
            }
        }
        self.rest = left.to_vec();
    }
}

impl Kind {
    fn step(&mut self, left: &[u8], micros: &mut u64) -> Step {
        match self {
            Self::Mp3 => mp3(left, micros),
            Self::Aac => aac(left, micros),
            Self::Wav(chunk) => wav(left, chunk, micros),
            Self::Ogg(stream) => ogg(left, stream, micros),
            Self::Unmeasured => Step::Past(count(left)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(audio: Audio, whole: &[u8], size: usize) -> u64 {
        let mut sound = Sound::new(audio);
        for part in whole.chunks(size) {
            sound.hear(part);
        }
        sound.millis()
    }

    fn each_way(audio: Audio, whole: &[u8], expected: u64) {
        for size in [1, 7, 100, 4096, whole.len()] {
            assert_eq!(heard(audio, whole, size), expected, "{audio:?} in parts of {size}");
        }
    }

    #[test]
    fn mp3_is_measured_by_its_frames() {
        let mut whole = b"ID3\x04\0\0\0\0\x01\0".to_vec();
        whole.extend([0xFF; 128]);
        whole.extend(wordperch_speech_api::contract::silence(100));
        each_way(Audio::Mp3, &whole, 2612);
        let slow: Vec<u8> = [[0xFF, 0xF3, 0x84, 0xC0].as_slice(), &[0; 188]].concat().repeat(50);
        each_way(Audio::Mp3, &slow, 1200);
    }

    #[test]
    fn wav_is_measured_by_its_rate_even_when_it_never_says_how_long_it_is() {
        let start = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0";
        let odd = b"LIST\x03\0\0\0abc\0";
        let open = [start.as_slice(), odd, b"data\xff\xff\xff\xff", &[0; 8000]].concat();
        each_way(Audio::Wav, &open, 500);
        let closed = [
            start.as_slice(),
            b"data\x80\x3e\0\0",
            &[0; 16_000],
            b"LIST\x04\0\0\0abcd",
        ]
        .concat();
        each_way(Audio::Wav, &closed, 1000);
    }

    #[test]
    fn aac_is_measured_by_its_frames() {
        let frame = [[0xFF, 0xF1, 0x50, 0x80, 0x0C, 0x9F, 0xFC].as_slice(), &[0; 93]].concat();
        each_way(Audio::Aac, &frame.repeat(43), 998);
    }

    fn page(place: u64, body: &[u8]) -> Vec<u8> {
        let mut page = b"OggS\0\0".to_vec();
        page.extend(place.to_le_bytes());
        page.extend([0; 12]);
        page.push(u8::try_from(body.len().div_ceil(255)).unwrap_or(0));
        page.extend(body.chunks(255).map(|one| u8::try_from(one.len()).unwrap_or(0)));
        page.extend(body);
        page
    }

    #[test]
    fn ogg_is_measured_by_the_place_each_page_names() {
        let opus = [
            page(0, b"OpusHead\x01\x01\x38\x01\x80\xbb\0\0\0\0\0"),
            page(48_312, &[1; 700]),
            page(u64::MAX, &[1; 20]),
            page(96_312, &[1; 300]),
        ];
        each_way(Audio::Ogg, &opus.concat(), 2000);
        let vorbis = [
            page(0, b"\x01vorbis\0\0\0\0\x01\x40\x1f\0\0\0\0\0\0"),
            page(4000, &[1; 40]),
        ];
        each_way(Audio::Ogg, &vorbis.concat(), 500);
        each_way(Audio::Ogg, &page(4000, b"something else altogether"), 0);
    }

    #[test]
    fn what_is_not_sound_measures_nothing() {
        for audio in [Audio::Mp3, Audio::Wav, Audio::Ogg, Audio::Aac, Audio::Flac] {
            each_way(audio, &b"<html>no sound at all</html>".repeat(9), 0);
        }
        assert!(!Sound::new(Audio::Flac).is_measured());
    }
}
