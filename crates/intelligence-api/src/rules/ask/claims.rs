use super::search::{focus_sentence, is_common};
use super::terms::{is_stopword, runs};
use crate::rules::pattern::Regex;
use crate::rules::text::{any_of, is, is_letter, is_lower, is_space, lower, string, trim, trimmed};
use wordperch_core::reading::sentences::ends_shortened;

const STEM: usize = 4;
const ENDING: usize = 3;
const LONGEST_BESIDE: usize = 240;
const LONGEST_REST: usize = 1_000;
const TITLES: &[&str] = &["mr", "mrs", "ms", "dr", "st", "prof", "capt", "col", "lieut", "rev"];

pub(crate) type Span = (usize, usize);

pub fn sentences(text: &[u16]) -> Vec<Span> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while let Some(&unit) = text.get(at) {
        at += 1;
        let line = unit == u16::from(b'\n');
        if !line && !ends_sentence(text, at) {
            continue;
        }
        while !line && text.get(at).is_some_and(|&c| any_of(".!?…\"”’')")(c)) {
            at += 1;
        }
        push_words(text, (from, at), &mut out);
        from = at;
    }
    push_words(text, (from, text.len()), &mut out);
    out
}

fn ends_sentence(text: &[u16], after: usize) -> bool {
    let Some(&mark) = after.checked_sub(1).and_then(|i| text.get(i)) else {
        return false;
    };
    if any_of("。！？")(mark) {
        return true;
    }
    if !any_of(".!?…")(mark) {
        return false;
    }
    let rest = text.get(after..).unwrap_or_default();
    let closing = rest.iter().take_while(|&&c| any_of(".!?…\"”’')")(c)).count();
    let next = rest.get(closing..).unwrap_or_default();
    if next.first().is_some_and(|&c| !is_space(c)) {
        return false;
    }
    let goes_on = trim(next).first().is_some_and(|&c| is_lower(u32::from(c)));
    let same_line = next.first() != Some(&u16::from(b'\n'));
    if goes_on && same_line {
        return false;
    }
    let before = text.get(..after - 1).unwrap_or_default();
    mark != u16::from(b'.') || !(names_a_title(before) || ends_shortened(before))
}

fn names_a_title(before: &[u16]) -> bool {
    let from = before
        .iter()
        .rposition(|&c| !is_letter(u32::from(c)))
        .map_or(0, |i| i + 1);
    let word = lower(before.get(from..).unwrap_or_default());
    TITLES.iter().any(|t| is(&word, t))
}

fn push_words(text: &[u16], (from, to): Span, out: &mut Vec<Span>) {
    let part = text.get(from..to).unwrap_or_default();
    let (a, b) = trimmed(part);
    let span = part.get(a..b).unwrap_or_default();
    if span.iter().any(|&c| wordperch_core::utf16::unit_is_letter(c)) {
        out.push((from + a, from + b));
    }
}

pub(super) fn claims(prose: &[u16], markers: &Regex) -> Vec<Vec<u16>> {
    let mut claimed: Vec<Vec<u16>> = Vec::new();
    let mut from = 0;
    for marker in markers.find_all(prose) {
        let said = prose.get(from..marker.start).unwrap_or_default();
        let claim = sentences(said)
            .last()
            .and_then(|&(a, b)| said.get(a..b))
            .map(<[u16]>::to_vec)
            .or_else(|| claimed.last().cloned())
            .unwrap_or_default();
        claimed.push(claim);
        from = marker.end;
    }
    claimed
}

pub(super) fn support(text: &[u16], claim: &[u16], focus: &[Vec<u16>]) -> Span {
    let span = supporting(text, claim).unwrap_or_else(|| focus_sentence(text, focus));
    unquoted(text, span)
}

fn unquoted(text: &[u16], (from, to): Span) -> Span {
    let said = text.get(from..to).unwrap_or_default();
    let marks = said.iter().filter(|&&c| any_of("\"“”")(c)).count();
    let wrapped = said.first().is_some_and(|&c| any_of("\"“")(c)) && said.last().is_some_and(|&c| any_of("\"”")(c));
    if wrapped && marks == 2 && to - from > 2 {
        (from + 1, to - 1)
    } else {
        (from, to)
    }
}

pub(super) fn around(text: &[u16], (from, to): Span) -> (Option<String>, Option<String>) {
    let spans = sentences(text);
    let beside = |(a, b): Span, gap: Span| {
        let between = text.get(gap.0..gap.1).unwrap_or_default();
        let apart = between.contains(&u16::from(b'\n')) || between.iter().any(|&c| is_letter(u32::from(c)));
        (!apart && b - a <= LONGEST_BESIDE).then(|| string(text.get(a..b).unwrap_or_default()))
    };
    let before = spans.iter().rev().find(|&&(_, b)| b <= from);
    let after = spans.iter().find(|&&(a, _)| a >= to);
    (
        before.and_then(|&span| beside(span, (span.1, from))),
        after.and_then(|&span| beside(span, (to, span.0))),
    )
}

pub(super) fn fitting(said: &[u16], most: usize) -> usize {
    if said.len() <= most {
        return said.len();
    }
    let room = said.get(..most).unwrap_or(said);
    let word = room.iter().rposition(|&c| is_space(c)).filter(|&at| at > most / 2);
    let halved = room.last().is_some_and(|c| (0xD800..0xDC00).contains(c));
    let end = word.unwrap_or(room.len() - usize::from(halved));
    let spaces = room.iter().take(end).rev().take_while(|&&c| is_space(c)).count();
    end - spaces
}

pub(super) fn left_open(said: &[u16]) -> Vec<u16> {
    said.iter().copied().chain([0x2026]).collect()
}

pub(super) fn rest_of(sentence: &[u16]) -> String {
    let rest = trim(sentence);
    let fits = fitting(rest, LONGEST_REST);
    let shown = rest.get(..fits).unwrap_or(rest);
    if fits < rest.len() {
        string(&left_open(shown))
    } else {
        string(shown)
    }
}

fn supporting(text: &[u16], claim: &[u16]) -> Option<Span> {
    let spans = sentences(text);
    let said: Vec<Vec<Vec<u16>>> = spans
        .iter()
        .map(|&(a, b)| telling_words(text.get(a..b).unwrap_or_default()))
        .collect();
    let mut wanted = telling_words(claim);
    wanted.sort_unstable();
    wanted.dedup();
    let mut scores = vec![(0, 0.0_f64); spans.len()];
    for word in &wanted {
        let holding: Vec<usize> = (0..spans.len())
            .filter(|&i| said.get(i).is_some_and(|s| s.iter().any(|w| alike(w, word))))
            .collect();
        let rarity = holding.iter().fold(0.0, |n, _| n + 1.0);
        for i in holding {
            if let Some((found, score)) = scores.get_mut(i) {
                *found += 1;
                *score += 1.0 / rarity;
            }
        }
    }
    let mut best: Option<(usize, f64)> = None;
    for (i, &(found, score)) in scores.iter().enumerate() {
        if found >= 2 && best.is_none_or(|(_, top)| score > top) {
            best = Some((i, score));
        }
    }
    best.and_then(|(i, _)| spans.get(i).copied())
}

fn telling_words(text: &[u16]) -> Vec<Vec<u16>> {
    let low = lower(text);
    runs(&low, is_letter, 3)
        .into_iter()
        .filter_map(|(a, b)| low.get(a..b))
        .filter(|w| !is_stopword(w) && !is_common(w))
        .map(<[u16]>::to_vec)
        .collect()
}

fn alike(a: &[u16], b: &[u16]) -> bool {
    let shared = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let endings = (a.len() - shared).max(b.len() - shared);
    endings == 0 || shared >= STEM && endings <= ENDING || shared == 3 && endings == 1 && a.len().min(b.len()) == 3
}

#[cfg(test)]
mod tests {
    use super::super::compose::markers;
    use super::*;
    use crate::rules::text::u;

    fn chosen(text: &str, claim: &str, focus: &str) -> String {
        let text = u(text);
        let (a, b) = support(&text, &u(claim), &[u(focus)]);
        string(text.get(a..b).unwrap())
    }

    const LANDING: &str = "Mara stood on the landing. The lamp had gone out before midnight. \
         “The tide had turned,” said Mr. Bell, and he folded the wet map. Mara said nothing.";

    #[test]
    fn a_quote_follows_the_claim_and_not_the_subject() {
        assert_eq!(
            chosen(LANDING, "Bell folds a map that is still wet.", "mara"),
            "“The tide had turned,” said Mr. Bell, and he folded the wet map."
        );
        assert_eq!(
            chosen(LANDING, "By midnight the lamps are out.", "mara"),
            "The lamp had gone out before midnight."
        );
    }

    #[test]
    fn a_claim_the_passage_does_not_word_keeps_the_subjects_sentence() {
        assert_eq!(
            chosen(LANDING, "She feels alone.", "mara"),
            "Mara stood on the landing."
        );
        assert_eq!(chosen(LANDING, "", "lamp"), "The lamp had gone out before midnight.");
    }

    #[test]
    fn a_quote_brings_its_neighbours_from_the_same_paragraph() {
        let text = u("One lamp is lit. The tide turns. Bell waits.\nNobody comes.");
        let beside = |said: &str| {
            let from = crate::rules::text::index_of(&text, &u(said)).unwrap();
            around(&text, (from, from + u(said).len()))
        };
        assert_eq!(
            beside("The tide turns."),
            (Some("One lamp is lit.".to_owned()), Some("Bell waits.".to_owned()))
        );
        assert_eq!(beside("Bell waits."), (Some("The tide turns.".to_owned()), None));
        assert_eq!(beside("Nobody comes."), (None, None));
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_word_and_keeps_its_rest() {
        let said = u("The lamp went out and Mara waited on the wet landing.");
        let cut = fitting(&said, 34);
        let (shown, rest) = said.split_at(cut);
        assert_eq!(string(&left_open(shown)), "The lamp went out and Mara waited…");
        assert_eq!(rest_of(rest), "on the wet landing.");
        assert_eq!(fitting(&said, said.len()), said.len());
    }

    #[test]
    fn a_sentence_without_spaces_is_cut_between_letters() {
        let said = u(&"\u{1F56F}".repeat(20));
        assert_eq!(fitting(&said, 15), 14);
        assert_eq!(string(said.get(..14).unwrap()), "\u{1F56F}".repeat(7));
    }

    #[test]
    fn the_rest_of_an_endless_sentence_ends_too() {
        let rest = rest_of(&u(&" and on".repeat(400)));
        assert!(rest.starts_with("and on and"), "{rest}");
        assert!(rest.ends_with('…') && rest.encode_utf16().count() <= LONGEST_REST + 1);
    }

    #[test]
    fn each_reference_owns_the_words_before_it() {
        let prose = u("Mara waits [1] and Bell folds the map [2]. The lamp is out.[3][4]\n- It is late [5]");
        let found: Vec<String> = claims(&prose, &markers().0).iter().map(|c| string(c)).collect();
        assert_eq!(
            found,
            [
                "Mara waits",
                "and Bell folds the map",
                "The lamp is out.",
                "The lamp is out.",
                "- It is late"
            ]
        );
    }

    #[test]
    fn sentences_keep_closing_quotes_and_titles_together() {
        let text = u("“Go!” she said. Dr. Bell left at 4.30 today.\n* * *\nNobody spoke");
        let found: Vec<String> = sentences(&text)
            .iter()
            .map(|&(a, b)| string(text.get(a..b).unwrap()))
            .collect();
        assert_eq!(
            found,
            ["“Go!” she said.", "Dr. Bell left at 4.30 today.", "Nobody spoke"]
        );
    }

    #[test]
    fn an_initial_belongs_to_the_name_after_it() {
        let text = u("It was found by Mr. F. Smith, of the museum. J. Marsh agreed. So did I. They left.");
        let found: Vec<String> = sentences(&text)
            .iter()
            .map(|&(a, b)| string(text.get(a..b).unwrap()))
            .collect();
        assert_eq!(
            found,
            [
                "It was found by Mr. F. Smith, of the museum.",
                "J. Marsh agreed.",
                "So did I.",
                "They left."
            ]
        );
    }
}
