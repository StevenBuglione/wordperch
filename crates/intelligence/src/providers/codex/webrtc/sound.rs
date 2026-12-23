use rusty_opus::OpusDecoder;
use wordperch_harness_api::{Failure, Problem};

use super::{MAX_DECODE_SAMPLES, SAMPLE_RATE};

const SIDES: usize = 2;
const MOST_CONCEALED: u64 = 5;

pub(super) struct Ear {
    decoder: Box<OpusDecoder>,
    next: Option<u64>,
    length: usize,
    both: Vec<f32>,
}

impl Ear {
    pub(super) fn new() -> Result<Self, Failure> {
        let decoder = OpusDecoder::new(SAMPLE_RATE, SIDES)
            .map_err(|_| Failure::new(Problem::Failed, "could not start voice decoder"))?;
        Ok(Self {
            decoder: Box::new(decoder),
            next: None,
            length: 0,
            both: vec![0.0; MAX_DECODE_SAMPLES * SIDES],
        })
    }

    pub(super) fn hear(&mut self, number: u64, packet: &[u8]) -> Vec<f32> {
        if packet.is_empty() {
            return Vec::new();
        }
        let missing = self.next.map_or(0, |next| number.saturating_sub(next));
        self.next = self.next.max(Some(number.saturating_add(1)));
        let mut sound = Vec::new();
        if self.length > 0 {
            for _ in 0..missing.min(MOST_CONCEALED) {
                self.decode(&[], self.length, &mut sound);
            }
        }
        if let Some(length) = self.decode(packet, MAX_DECODE_SAMPLES, &mut sound) {
            self.length = length;
        }
        sound
    }

    fn decode(&mut self, packet: &[u8], length: usize, sound: &mut Vec<f32>) -> Option<usize> {
        let length = self.decoder.decode(packet, length, &mut self.both).ok()?;
        let heard = self.both.as_chunks::<SIDES>().0.iter().take(length);
        sound.extend(heard.map(|[left, right]| f32::midpoint(*left, *right)));
        Some(length)
    }
}

#[cfg(test)]
mod tests {
    use super::super::FRAME_SAMPLES;
    use super::*;

    const LARGEST_ERROR: f32 = 0.02;

    fn packets(mut stream: &[u8]) -> Vec<&[u8]> {
        let mut packets = Vec::new();
        while let Some((length, rest)) = stream.split_first_chunk::<2>() {
            let (packet, rest) = rest.split_at(usize::from(u16::from_le_bytes(*length)));
            packets.push(packet);
            stream = rest;
        }
        packets
    }

    fn sound(pcm: &[u8]) -> Vec<f32> {
        let samples = pcm.as_chunks::<2>().0.iter();
        samples
            .map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32_767.0)
            .collect()
    }

    fn power(sound: impl Iterator<Item = f32>) -> f32 {
        sound.map(|sample| sample * sample).sum()
    }

    fn sounds_like_libopus(stream: &[u8], pcm: &[u8]) {
        let (packets, wanted) = (packets(stream), sound(pcm));
        assert_eq!(
            packets.iter().filter(|packet| packet.is_empty()).count(),
            3,
            "lost packets"
        );
        let mut ear = Ear::new().unwrap();
        let mut heard = Vec::new();
        for (number, packet) in (0..).zip(&packets) {
            heard.extend(ear.hear(number, packet));
        }
        assert_eq!(heard.len(), wanted.len());
        let frames = heard.chunks(FRAME_SAMPLES).zip(wanted.chunks(FRAME_SAMPLES));
        for (number, (heard, wanted)) in frames.enumerate() {
            let missed = power(heard.iter().zip(wanted).map(|(heard, wanted)| heard - wanted));
            let share = missed / power(wanted.iter().copied()).max(0.001);
            assert!(share < LARGEST_ERROR, "packet {number} is off by {share}");
        }
    }

    #[test]
    fn every_opus_coding_sounds_as_libopus_plays_it() {
        sounds_like_libopus(
            include_bytes!("../../../../../../tests/fixtures/voice/mono.packets"),
            include_bytes!("../../../../../../tests/fixtures/voice/mono.pcm"),
        );
        sounds_like_libopus(
            include_bytes!("../../../../../../tests/fixtures/voice/stereo.packets"),
            include_bytes!("../../../../../../tests/fixtures/voice/stereo.pcm"),
        );
    }

    #[test]
    fn a_long_gap_is_not_filled_and_an_old_packet_adds_no_silence() {
        let stream = include_bytes!("../../../../../../tests/fixtures/voice/mono.packets");
        let packets = packets(stream);
        let mut ear = Ear::new().unwrap();
        assert_eq!(ear.hear(400, packets[0]).len(), FRAME_SAMPLES, "the first packet");
        assert_eq!(ear.hear(402, packets[1]).len(), FRAME_SAMPLES * 2);
        assert_eq!(ear.hear(900, packets[2]).len(), FRAME_SAMPLES * 6);
        assert_eq!(ear.hear(899, packets[3]).len(), FRAME_SAMPLES);
        assert_eq!(ear.hear(901, &[]), Vec::<f32>::new());
    }
}
