use std::collections::{HashMap, HashSet};

const LEAST_KATAKANA: usize = 3;
const KATAKANA_TIMES: usize = 3;
const NAME_TIMES: usize = 5;
const EXPECTED_BY_NOW: usize = 4;
const HELD_TOGETHER: usize = 5;

pub(super) const fn kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9f}')
}

const fn katakana(c: char) -> bool {
    matches!(c, '\u{30a1}'..='\u{30fa}' | '\u{30fc}')
}

pub(super) const fn han(c: char) -> bool {
    matches!(c, '\u{3005}'..='\u{3007}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

pub(super) const fn unspaced(c: char) -> bool {
    let thai_or_lao = matches!(c, '\u{e01}'..='\u{e4e}' | '\u{e81}'..='\u{ecf}' | '\u{edc}'..='\u{edf}');
    let burmese_or_khmer = matches!(c, '\u{1000}'..='\u{103f}' | '\u{1050}'..='\u{109f}' | '\u{1780}'..='\u{17d7}');
    kana(c) || han(c) || thai_or_lao || burmese_or_khmer
}

fn stretches(text: &str, of: fn(char) -> bool) -> impl Iterator<Item = &str> {
    text.split(move |c| !of(c)).filter(|stretch| !stretch.is_empty())
}

fn katakana_words(text: &str) -> impl Iterator<Item = &str> {
    stretches(text, katakana).filter(|word| word.chars().count() >= LEAST_KATAKANA)
}

fn pieces(text: &str) -> impl Iterator<Item = &str> {
    stretches(text, han).flat_map(|stretch| {
        let starts: Vec<usize> = stretch
            .char_indices()
            .map(|(at, _)| at)
            .chain([stretch.len()])
            .collect();
        let of = |length: usize| {
            let ends = starts.iter().skip(length);
            let ends = starts.iter().zip(ends);
            ends.filter_map(|(from, to)| stretch.get(*from..*to))
                .collect::<Vec<_>>()
        };
        [of(2), of(3)].concat()
    })
}

pub(super) fn signs(text: &str) -> impl Iterator<Item = &str> {
    katakana_words(text).chain(pieces(text))
}

fn count<T: std::hash::Hash + Eq>(all: impl Iterator<Item = T>) -> HashMap<T, usize> {
    let mut counts = HashMap::new();
    for one in all {
        *counts.entry(one).or_default() += 1;
    }
    counts
}

fn length(texts: &[&str]) -> usize {
    texts
        .iter()
        .map(|text| text.chars().filter(|c| unspaced(*c)).count())
        .sum()
}

pub(super) fn names(read: &[&str], ahead: &[&str]) -> HashSet<String> {
    let known: HashSet<&str> = read.iter().flat_map(|text| signs(text)).collect();
    let letters = count(read.iter().chain(ahead).flat_map(|text| text.chars()));
    let (so_far, left) = (length(read), length(ahead));
    let together = |piece: &str, times: usize| {
        let rarest = piece.chars().filter_map(|c| letters.get(&c)).min();
        rarest.is_some_and(|rarest| times * HELD_TOGETHER >= *rarest)
    };
    let new = |piece: &str, times: usize| {
        times >= NAME_TIMES && times * so_far >= EXPECTED_BY_NOW * left && together(piece, times)
    };
    let foreign = count(ahead.iter().flat_map(|text| katakana_words(text)));
    let foreign = foreign.into_iter().filter(|(_, times)| *times >= KATAKANA_TIMES);
    let native = count(ahead.iter().flat_map(|text| pieces(text)));
    let native = native.into_iter().filter(|(piece, times)| new(piece, *times));
    let found = foreign.chain(native).map(|(sign, _)| sign);
    found.filter(|sign| !known.contains(sign)).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(read: &str, ahead: &str) -> HashSet<String> {
        names(&[read], &[ahead])
    }

    #[test]
    fn a_name_that_keeps_coming_up_only_ahead_is_found() {
        let read = "孔明坐在城上彈琴，司馬懿引兵而退。眾將皆不知其意。".repeat(20);
        let ahead = "姜維大怒，便引兵出城。姜維曰：「不可！」";
        let new = found(&read, &ahead.repeat(5));
        assert!(new.contains("姜維") && !new.contains("引兵"), "{new:?}");
        assert!(!found(&read, ahead).contains("姜維"), "twice is too few to tell");
        assert!(
            found("孔明", &ahead.repeat(5)).is_empty(),
            "too little was read to tell"
        );
    }

    #[test]
    fn a_foreign_name_in_katakana_is_found_whole() {
        let ahead = "マリユスは戸を開けた。マリユスは笑った。マリユスはコゼットを見た。";
        assert_eq!(
            found("ジャン・ヴァルジャンは歩いた。", ahead),
            HashSet::from(["マリユス".to_owned()])
        );
        assert!(signs("マリユスだ").any(|sign| sign == "マリユス"));
        assert!(!signs("マリユスカだ").any(|sign| sign == "マリユス"));
    }
}
