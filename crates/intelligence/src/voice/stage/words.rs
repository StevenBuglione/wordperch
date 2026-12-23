use wordperch_core::utf16;

const BYTES_IN_A_MILLISECOND: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    pub(super) at: usize,
    pub(super) end: usize,
    pub(super) said: String,
    pub(super) plain: String,
    pub(super) sound: usize,
    pub(super) opens: bool,
}

impl Word {
    pub(super) fn capital(&self) -> bool {
        self.said.chars().nth(1).is_some() && self.said.starts_with(char::is_uppercase)
    }

    pub(super) fn shouted(&self) -> bool {
        self.capital() && !self.said.contains(char::is_lowercase)
    }
}

const fn joins(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | ',' | ';' | '-')
}

const fn quote(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

fn inside(c: char) -> bool {
    utf16::is_letter_or_digit(c) || matches!(c, '\u{0300}'..='\u{036f}')
}

pub(super) fn owner(word: &str) -> &str {
    let word = word
        .strip_suffix(['s', 'S'])
        .filter(|rest| rest.ends_with(quote))
        .unwrap_or(word);
    word.trim_end_matches(quote)
}

fn plain(word: &str) -> String {
    let lower = word.to_lowercase();
    lower.chars().map(|c| if quote(c) { '\'' } else { c }).collect()
}

pub(super) fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut word = String::new();
    let (mut at, mut begins) = (0, 0);
    let mut opens = true;
    for c in text.chars().chain([' ']) {
        if inside(c) || (quote(c) && !word.is_empty()) {
            if word.is_empty() {
                begins = at;
            }
            word.push(c);
        } else if !word.is_empty() {
            let said = word.trim_end_matches(quote).to_owned();
            out.push(Word {
                at: begins,
                end: begins + utf16::utf16_len(&said),
                plain: plain(&said),
                said,
                sound: 0,
                opens,
            });
            word.clear();
            opens = !joins(c);
        } else {
            opens |= !joins(c);
        }
        at += c.len_utf16();
    }
    out
}

#[derive(Debug, Default)]
pub(super) struct Said {
    whole: String,
    unread: String,
    read: usize,
    sound: usize,
    pub(super) words: Vec<Word>,
}

impl Said {
    pub(super) const fn sounds(&mut self, bytes: usize) {
        self.sound = self.sound.saturating_add(bytes);
    }

    pub(super) fn hear(&mut self, text: &str, last: bool) -> usize {
        let before = self.words.len();
        let piece = if last { self.missing(text) } else { text };
        self.whole.push_str(piece);
        self.unread.push_str(piece);
        let ends = if last {
            self.unread.len()
        } else {
            let gap = self
                .unread
                .char_indices()
                .rev()
                .find(|(_, c)| !inside(*c) && !quote(*c));
            gap.map_or(0, |(at, c)| at + c.len_utf8())
        };
        let left = self.unread.split_off(ends);
        let ready = std::mem::replace(&mut self.unread, left);
        let sound = self.sound / BYTES_IN_A_MILLISECOND;
        self.words.extend(words(&ready).into_iter().map(|word| Word {
            at: word.at + self.read,
            end: word.end + self.read,
            sound,
            ..word
        }));
        self.read += utf16::utf16_len(&ready);
        before
    }

    fn missing<'a>(&self, whole: &'a str) -> &'a str {
        whole.strip_prefix(self.whole.as_str()).unwrap_or_default()
    }

    pub(super) fn end(&self) -> (usize, usize) {
        (utf16::utf16_len(&self.whole), self.sound / BYTES_IN_A_MILLISECOND)
    }

    pub(super) fn find(&self, wanted: &[Word]) -> Option<&Word> {
        let same = |run: &[Word]| run.iter().zip(wanted).all(|(said, wanted)| said.plain == wanted.plain);
        let runs = self.words.windows(wanted.len().max(1));
        (!wanted.is_empty())
            .then(|| runs.rev().find(|run| same(run))?.first())
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plains(words: &[Word]) -> Vec<&str> {
        words.iter().map(|word| word.plain.as_str()).collect()
    }

    #[test]
    fn words_keep_their_place_and_lose_their_punctuation() {
        let found = words("“Jory’s key,” she said — don't!");
        assert_eq!(plains(&found), ["jory's", "key", "she", "said", "don't"]);
        assert_eq!(found.first().map(|word| (word.at, word.end)), Some((1, 7)));
        assert_eq!(owner("Jory’s"), "Jory");
        assert_eq!(owner("James'"), "James");
        assert_eq!(owner("Boss"), "Boss");
    }

    #[test]
    fn a_word_counts_once_it_is_whole_and_remembers_when_it_was_heard() {
        let mut said = Said::default();
        said.hear("Jo", false);
        assert_eq!(plains(&said.words), Vec::<&str>::new());
        said.sounds(4_800);
        said.hear("ry keeps", false);
        said.sounds(48_000);
        said.hear(" the key.", false);
        said.hear("Jory keeps the key. Always", true);
        assert_eq!(plains(&said.words), ["jory", "keeps", "the", "key", "always"]);
        let marks: Vec<_> = said.words.iter().map(|word| (word.at, word.sound)).collect();
        assert_eq!(marks, [(0, 100), (5, 1_100), (11, 1_100), (15, 1_100), (20, 1_100)]);
    }

    #[test]
    fn a_transcript_that_comes_all_at_once_is_read_whole() {
        let mut said = Said::default();
        assert_eq!(said.hear("Jory keeps the key", true), 0);
        assert_eq!(said.words.len(), 4);
        assert_eq!(said.find(&words("KEEPS the, key")).map(|word| word.at), Some(5));
        assert_eq!(said.find(&words("lost the key")), None);
        assert_eq!(said.find(&[]), None);
    }
}
