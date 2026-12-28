use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::ask::clean_line;
use super::pattern::{Case, P, Regex};
use super::scope::Scope;
use super::text::{
    cp_at, index_of, index_of_any, int, is_letter, last_index_of_any, lower, squeeze, string, take, trim, trim_by,
    trim_end, u,
};
use crate::tasks::problems;
use wordperch_core::numeric::{Approx, Saturate};
use wordperch_core::utf16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WordMoment {
    pub chapter: i32,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordLookup {
    pub word: String,
    pub part_of_speech: Option<String>,
    pub definition: Option<String>,
    pub defined_by: Option<String>,
    pub define_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub define_code: Option<String>,
    pub translate_to: Option<String>,
    pub translation: Option<String>,
    pub sentence_translation: Option<String>,
    pub translate_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translate_code: Option<String>,
    pub needs_account: bool,
    pub up_to: Option<i32>,
    pub count: i32,
    pub first_chapter: Option<i32>,
    pub moments: Vec<WordMoment>,
}

impl WordLookup {
    fn undefined(&mut self, (code, said): (&str, &str)) {
        self.define_code = Some(code.to_owned());
        self.define_reason = Some(said.to_owned());
    }

    fn untranslated(&mut self, (code, said): (&str, &str)) {
        self.translate_code = Some(code.to_owned());
        self.translate_reason = Some(said.to_owned());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WordDraft {
    pub part_of_speech: String,
    pub definition: String,
    pub translation: String,
    pub sentence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WordLocation {
    pub edition: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordInput {
    pub word: String,
    pub sentence: Option<String>,
    pub translate_to: Option<String>,
    pub define: bool,
    pub location: Option<WordLocation>,
}

pub const LANGUAGES: [(&str, &str); 15] = [
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
    ("sv", "Swedish"),
    ("pl", "Polish"),
    ("ru", "Russian"),
    ("ja", "Japanese"),
    ("zh", "Chinese"),
    ("ko", "Korean"),
    ("ar", "Arabic"),
    ("hi", "Hindi"),
    ("en", "English"),
];

pub fn clean_word(raw: &str) -> Option<String> {
    let units = u(raw);
    let w = trim_by(trim(&units), |c| !utf16::unit_is_letter(c));
    if w.is_empty() || w.len() > 48 {
        return None;
    }
    let (first, mut i) = cp_at(w, 0);
    if !is_letter(first) {
        return None;
    }
    let mut more = 0;
    while i < w.len() {
        let (cp, width) = cp_at(w, i);
        let mark = char::from_u32(cp).is_some_and(|c| {
            use unicode_general_category::{GeneralCategory as G, get_general_category};
            matches!(
                get_general_category(c),
                G::NonspacingMark | G::SpacingMark | G::EnclosingMark
            )
        });
        if !(is_letter(cp) || mark || cp == 0x27 || cp == 0x2019 || cp == 0x2D) {
            return None;
        }
        more += 1;
        i += width;
    }
    (more <= 47).then(|| string(w))
}

#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    entries: HashMap<String, (String, String)>,
}

impl Dictionary {
    pub fn new(entries: HashMap<String, (String, String)>) -> Self {
        Self { entries }
    }

    pub fn read(text: &str) -> Self {
        let mut entries = HashMap::new();
        for line in utf16::lines(text) {
            if utf16::is_blank(line) || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if let &[key, part, definition] = parts.as_slice()
                && !utf16::is_blank(key)
                && !utf16::is_blank(definition)
            {
                let definition = utf16::take(utf16::trim(definition), 400).into_owned();
                entries
                    .entry(utf16::trim(key).to_lowercase())
                    .or_insert((utf16::trim(part).to_owned(), definition));
            }
        }
        Self { entries }
    }

    pub fn look_up(&self, word: &str) -> Option<&(String, String)> {
        let w = word.to_lowercase().replace('’', "'");
        forms(&w).iter().find_map(|f| self.entries.get(f))
    }
}

fn forms(w: &str) -> Vec<String> {
    let units = u(w);
    let n = units.len();
    let ends = |s: &str| units.ends_with(&u(s));
    let cut = |k: usize, add: &str| format!("{}{add}", string(units.get(..n - k).unwrap_or_default()));
    let mut out = vec![w.to_owned()];
    if ends("'s") {
        out.push(cut(2, ""));
    }
    if ends("ies") && n > 4 {
        out.push(cut(3, "y"));
    }
    if ends("es") && n > 3 {
        out.push(cut(2, ""));
    }
    if ends("s") && n > 3 {
        out.push(cut(1, ""));
    }
    if ends("ied") && n > 4 {
        out.push(cut(3, "y"));
    }
    if ends("ed") && n > 3 {
        out.push(cut(2, ""));
        out.push(cut(1, ""));
    }
    if ends("ing") && n > 5 {
        out.push(cut(3, ""));
        out.push(cut(3, "e"));
    }
    if ends("ly") && n > 4 {
        out.push(cut(2, ""));
    }
    let mut distinct: Vec<String> = Vec::new();
    for f in out {
        if !distinct.contains(&f) {
            distinct.push(f);
        }
    }
    distinct
}

fn bounded_word(word: &str, case: Case) -> Regex {
    let edge = super::ask::letter_or_number;
    Regex::new(
        P::Seq(vec![P::NotAfter(edge), P::Lit(u(word)), P::NotBefore(edge)]),
        0,
        case,
    )
}

pub fn word_in_book(scope: &Scope, word: &str) -> (i32, Option<i32>, Vec<WordMoment>) {
    let pattern = bounded_word(word, Case::Unicode);
    let mut count = 0;
    let mut hits: Vec<WordMoment> = Vec::new();
    for p in &scope.passages {
        let found = pattern.find_all(&p.text);
        let Some(first) = found.first() else {
            continue;
        };
        count += found.len();
        if hits.iter().any(|h| h.chapter == p.chapter) {
            continue;
        }
        let text = &p.text;
        let at = first.start;
        let start = match last_index_of_any(text, ".!?\n", at.saturating_sub(1)) {
            Some(i) if i < at => i + 1,
            _ => 0,
        };
        let stop = index_of_any(text, ".!?\n", at).map_or(text.len(), |i| i + 1);
        let mut from = start;
        while from < stop
            && text
                .get(from)
                .is_some_and(|&unit| wordperch_core::reading::unit_is_whitespace(unit))
        {
            from += 1;
        }
        let line = trim(text.get(from..stop).unwrap_or_default());
        let shown = if line.len() <= 160 {
            line.to_vec()
        } else {
            let mut cut = trim_end(take(line, 157)).to_vec();
            cut.push(0x2026);
            cut
        };
        let begin = p.start + int(from);
        hits.push(WordMoment {
            chapter: p.chapter.max(0),
            quote: string(&shown),
            href: p.href.clone(),
            start: begin,
            end: begin + int(line.len().min(stop - from)),
        });
    }
    let first = hits.first().map(|h| h.chapter).filter(|&chapter| scope.prints(chapter));
    let moments = if hits.len() <= 5 {
        hits
    } else {
        let step = Approx::<f64>::approx(hits.len() - 1) / 4.0;
        let mut picked: Vec<WordMoment> = Vec::new();
        for i in 0..5 {
            let Some(m) = hits.get(Saturate::<usize>::saturate(f64::from(i) * step)) else {
                continue;
            };
            if !picked.contains(m) {
                picked.push(m.clone());
            }
        }
        picked
    };
    (int(count), first, moments)
}

fn word_at(text: &[u16], at: usize) -> Option<((usize, usize), (usize, usize))> {
    let last = text.len().checked_sub(1)?;
    let here = at.min(last);
    let in_word = |k: usize| {
        text.get(k)
            .is_some_and(|&c| utf16::unit_is_letter_or_digit(c) || c == 0x27 || c == 0x2019 || c == 0x2D)
    };
    let letter = |k: usize| text.get(k).is_some_and(|&c| utf16::unit_is_letter(c));
    if !letter(here) {
        return None;
    }
    let (mut start, mut end) = (here, here);
    while start > 0 && in_word(start - 1) {
        start -= 1;
    }
    while end < last && in_word(end + 1) {
        end += 1;
    }
    while start < end && !letter(start) {
        start += 1;
    }
    while end > start && !letter(end) {
        end -= 1;
    }
    let line_start = match last_index_of_any(text, ".!?\n", start.saturating_sub(1)) {
        Some(stop) if stop < start => stop + 1,
        _ => 0,
    };
    let line_end = index_of_any(text, ".!?\n", end).unwrap_or(last);
    Some(((start, end), (line_start, line_end)))
}

fn confirmed_sentence(scope: &Scope, edition: Option<&str>, input: &WordInput, word: &str) -> Option<String> {
    scope.up_to?;
    let w = u(word);
    let Some(at) = &input.location else {
        let hint = input.sentence.as_deref().map(utf16::trim).filter(|h| !h.is_empty());
        let Some(hint) = hint else { return Some(word.to_owned()) };
        let hint = u(hint);
        if hint.len() > 400 {
            return None;
        }
        let index = bounded_word(word, Case::Exact).find(&hint, 0)?.start;
        for p in &scope.passages {
            let Some(pos) = index_of(&p.text, &hint) else { continue };
            let Some(((start, end), (line_start, line_end))) = word_at(&p.text, pos + index) else {
                continue;
            };
            let resolved = trim(p.text.get(line_start..=line_end).unwrap_or_default());
            if p.text.get(start..=end) == Some(w.as_slice()) && resolved == hint.as_slice() {
                return Some(string(resolved));
            }
        }
        return None;
    };
    if Some(at.edition.as_str()) != edition || at.start < 0 || at.end <= at.start {
        return None;
    }
    let mut inside = scope
        .passages
        .iter()
        .filter(|p| p.href == at.href && p.start <= at.start && at.end <= p.end);
    let p = inside.next()?;
    if inside.next().is_some() {
        return None;
    }
    let (from, to) = (at.start - p.start, at.end - p.start);
    if !wordperch_core::reading::anchor::valid_offsets(&p.text, from, to) {
        return None;
    }
    let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
    let ((start, end), (line_start, line_end)) = word_at(&p.text, from)?;
    if start != from || end + 1 != to || p.text.get(start..=end) != Some(w.as_slice()) {
        return None;
    }
    let text = squeeze(trim(p.text.get(line_start..=line_end)?));
    Some(if text.len() <= 400 {
        string(&text)
    } else {
        word.to_owned()
    })
}

type Why = (&'static str, &'static str);

const NOT_SYNCED: Why = (
    "word_not_synced",
    "This word isn’t in the synced passage yet. Reopen it after your reading position syncs.",
);
const NO_ONE_DEFINES: Why = (
    "word_account_required",
    "Defining words needs an AI account. Connect one and choose it for Word.",
);
const NO_ONE_TRANSLATES: Why = (
    "word_account_required",
    "Translating needs an AI account. Connect one and choose it for Word.",
);
const UNDEFINED: Why = (
    "word_undefined",
    "The model didn't define this word. Try again or pick another model.",
);
const UNTRANSLATED: Why = (
    "word_untranslated",
    "The model didn't translate this word. Try again or pick another model.",
);

const RETHROWN: [&str; 6] = [
    "intelligence_conflict",
    "provider_grant_required",
    "provider_task_unsupported",
    "sign_in_required",
    "invalid_question",
    "ai_task_stopped",
];

#[derive(Debug, Clone)]
pub struct Lookup {
    pub out: WordLookup,
    word: String,
    sentence: Option<String>,
    language: Option<&'static str>,
    ask_define: bool,
}

impl Lookup {
    pub fn start(
        scope: &Scope,
        edition: Option<&str>,
        input: &WordInput,
        dictionary: Option<&Dictionary>,
        model: bool,
    ) -> Result<Self, &'static str> {
        let word = clean_word(&input.word).ok_or("invalid_word")?;
        let language = match &input.translate_to {
            Some(code) => Some(
                LANGUAGES
                    .iter()
                    .find(|(c, _)| c == code)
                    .map(|&(_, l)| l)
                    .ok_or("invalid_word")?,
            ),
            None => None,
        };
        let (count, first, moments) = if scope.up_to.is_none() {
            (0, None, Vec::new())
        } else {
            word_in_book(scope, &word)
        };
        let sentence = if count == 0 || !model {
            None
        } else {
            confirmed_sentence(scope, edition, input, &word)
        };
        let mut out = WordLookup {
            word: word.clone(),
            part_of_speech: None,
            definition: None,
            defined_by: None,
            define_reason: None,
            define_code: None,
            translate_to: input.translate_to.clone(),
            translation: None,
            sentence_translation: None,
            translate_reason: None,
            translate_code: None,
            needs_account: false,
            up_to: scope.reached(),
            count,
            first_chapter: first,
            moments,
        };
        let mut ask_define = false;
        if input.define {
            if model && sentence.is_some() {
                ask_define = true;
            } else if let Some((pos, definition)) = dictionary.and_then(|d| d.look_up(&word)) {
                out.part_of_speech = Some(pos.clone()).filter(|p| !utf16::is_blank(p));
                out.definition = Some(definition.clone());
                out.defined_by = Some("dictionary".into());
            } else if !model {
                out.undefined(NO_ONE_DEFINES);
                out.needs_account = true;
            } else {
                out.undefined(NOT_SYNCED);
            }
        }
        Ok(Self {
            out,
            word,
            sentence,
            language,
            ask_define,
        })
    }

    pub fn define(&self) -> Option<(&str, &str)> {
        self.ask_define
            .then(|| (self.word.as_str(), self.sentence.as_deref().unwrap_or_default()))
    }

    pub fn defined(&mut self, reply: Result<WordDraft, String>) -> Result<(), String> {
        match reply {
            Ok(d) => match clean_line(&d.definition, 240) {
                None => {
                    self.out.undefined(UNDEFINED);
                }
                Some(definition) => {
                    self.out.part_of_speech = clean_line(&d.part_of_speech, 20).map(|p| string(&lower(&u(&p))));
                    self.out.definition = Some(definition);
                    self.out.defined_by = Some("model".into());
                }
            },
            Err(reason) if RETHROWN.contains(&reason.as_str()) => return Err(reason),
            Err(reason) => self.out.undefined((&reason, problems::words(&reason))),
        }
        Ok(())
    }

    pub fn translate(&mut self, model: bool) -> Option<(String, String, &'static str)> {
        let language = self.language?;
        if !model {
            self.out.untranslated(NO_ONE_TRANSLATES);
            self.out.needs_account = true;
            return None;
        }
        let Some(sentence) = self.sentence.clone() else {
            self.out.untranslated(NOT_SYNCED);
            return None;
        };
        Some((self.word.clone(), sentence, language))
    }

    pub fn translated(&mut self, reply: Result<WordDraft, String>) -> Result<(), String> {
        match reply {
            Ok(t) => match clean_line(&t.translation, 80) {
                None => {
                    self.out.untranslated(UNTRANSLATED);
                }
                Some(translation) => {
                    self.out.translation = Some(translation);
                    self.out.sentence_translation =
                        clean_line(&t.sentence, 480).filter(|_| self.sentence.as_deref() != Some(self.word.as_str()));
                }
            },
            Err(reason) if RETHROWN.contains(&reason.as_str()) => return Err(reason),
            Err(reason) => self.out.untranslated((&reason, problems::words(&reason))),
        }
        Ok(())
    }
}
