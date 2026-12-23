use serde_json::{Value, json};

const BYTES_IN_A_MILLISECOND: usize = 48;

#[derive(Debug, Default)]
pub(crate) struct Playback {
    clock: usize,
    item: String,
    part: u64,
    began: usize,
    ends: usize,
    sent: usize,
}

impl Playback {
    pub(crate) const fn passes(&mut self, bytes: usize) {
        self.clock = self.clock.saturating_add(bytes);
    }

    pub(crate) fn sounds(&mut self, item: &str, part: u64, bytes: usize) {
        if self.item != item || self.part != part {
            item.clone_into(&mut self.item);
            self.part = part;
            self.began = self.ends.max(self.clock);
            self.ends = self.began;
            self.sent = 0;
        }
        self.ends = self.ends.max(self.clock).saturating_add(bytes);
        self.sent = self.sent.saturating_add(bytes);
    }

    pub(crate) fn forget(&mut self) {
        self.item.clear();
        self.ends = self.clock;
    }

    pub(crate) fn cut(&mut self) -> Option<Value> {
        let left = self.ends.saturating_sub(self.clock);
        let item = std::mem::take(&mut self.item);
        self.forget();
        if left == 0 || item.is_empty() {
            return None;
        }
        let heard = self.sent.saturating_sub(left) / BYTES_IN_A_MILLISECOND;
        Some(
            json!({"type": "conversation.item.truncate", "item_id": item, "content_index": self.part,
            "audio_end_ms": heard}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 48_000;

    fn heard(cut: Option<Value>) -> Option<u64> {
        cut?.get("audio_end_ms")?.as_u64()
    }

    #[test]
    fn the_service_is_told_how_much_was_heard_by_the_microphones_own_clock() {
        let mut playback = Playback::default();
        playback.passes(SECOND);
        playback.sounds("a", 0, 3 * SECOND);
        playback.passes(SECOND);
        assert_eq!(
            playback.cut(),
            Some(
                json!({"type": "conversation.item.truncate", "item_id": "a", "content_index": 0,
                "audio_end_ms": 1_000})
            )
        );
        assert_eq!(playback.cut(), None, "once");
    }

    #[test]
    fn an_answer_heard_to_its_end_is_left_whole() {
        let mut playback = Playback::default();
        playback.sounds("a", 0, SECOND);
        playback.passes(2 * SECOND);
        assert_eq!(playback.cut(), None);
    }

    #[test]
    fn a_gap_in_the_sound_is_not_counted_as_heard() {
        let mut playback = Playback::default();
        playback.sounds("a", 0, SECOND);
        playback.passes(3 * SECOND);
        playback.sounds("a", 0, 2 * SECOND);
        playback.passes(SECOND);
        assert_eq!(heard(playback.cut()), Some(2_000));
    }

    #[test]
    fn a_second_part_waits_for_the_first_to_finish() {
        let mut playback = Playback::default();
        playback.sounds("a", 0, SECOND);
        playback.sounds("a", 1, SECOND);
        playback.passes(SECOND + SECOND / 2);
        let cut = playback.cut();
        assert_eq!(cut.as_ref().and_then(|cut| cut.get("content_index")), Some(&json!(1)));
        assert_eq!(heard(cut), Some(500));
    }

    #[test]
    fn an_answer_cut_before_its_first_sound_was_heard_not_at_all() {
        let mut playback = Playback::default();
        playback.sounds("a", 0, SECOND);
        assert_eq!(heard(playback.cut()), Some(0));
        playback.sounds("", 0, SECOND);
        assert_eq!(playback.cut(), None, "nothing to name");
    }
}
