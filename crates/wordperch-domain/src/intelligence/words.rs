//! Define and Translate (Kotlin `assistant/Words.kt`): a word the reader picked, what it means, how it reads in
//! another language, and where it comes up in what they've read so far.
//!
//! [`Lookup::start`] does everything that needs no model. A definition from the owner's dictionary file needs none;
//! otherwise [`Lookup::define`] says what to ask a model and [`Lookup::defined`] takes its answer, and the same for a
//! translation. Only the word and a sentence of confirmed reading are ever given to a model.

#![allow(
    clippy::many_single_char_names,
    reason = "the word's and the sentence's ends, as `wordAt` names them"
)]

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::ask::clean_line;
use super::pattern::{Case, P, Regex};
use super::scope::Scope;
use super::text::{
    cp_at, index_of, index_of_any, int, is_letter, last_index_of_any, lower, squeeze, string, take, trim, trim_by,
    trim_end, u,
};
use crate::kotlin;

/// `WordMoment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WordMoment {
    pub chapter: i32,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// `WordLookup`, its fields in Kotlin's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordLookup {
    pub word: String,
    pub part_of_speech: Option<String>,
    pub definition: Option<String>,
    pub defined_by: Option<String>,
    pub define_reason: Option<String>,
    pub translate_to: Option<String>,
    pub translation: Option<String>,
    pub sentence_translation: Option<String>,
    pub translate_reason: Option<String>,
    pub needs_account: bool,
    pub up_to: Option<i32>,
    pub count: i32,
    pub first_chapter: Option<i32>,
    pub moments: Vec<WordMoment>,
}

/// `WordDraft`: what a model gives back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WordDraft {
    pub part_of_speech: String,
    pub definition: String,
    pub translation: String,
    pub sentence: String,
}

/// `WordLocation`: half-open UTF-16 offsets in a section of an edition.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WordLocation {
    pub edition: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
}

/// The parts of `WordRequest` a lookup reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordInput {
    pub word: String,
    pub sentence: Option<String>,
    pub translate_to: Option<String>,
    pub define: bool,
    pub location: Option<WordLocation>,
}

/// `translationLanguages`, in Kotlin's order.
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

/// `cleanWord`: the word without quotes or punctuation, or `None` when it isn't one.
pub fn clean_word(raw: &str) -> Option<String> {
    let units = u(raw);
    let w = trim_by(trim(&units), |c| !kotlin::unit_is_letter(c));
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

/// `LocalDictionary`: the owner's dictionary file, one `word<TAB>part of speech<TAB>definition` a line.
#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    entries: HashMap<String, (String, String)>,
}

impl Dictionary {
    pub fn new(entries: HashMap<String, (String, String)>) -> Self {
        Self { entries }
    }

    /// The file's entries; `#` lines and blank lines are skipped, the first entry for a word kept.
    pub fn read(text: &str) -> Self {
        let mut entries = HashMap::new();
        for line in kotlin::lines(text) {
            if kotlin::is_blank(line) || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if parts.len() == 3 && !kotlin::is_blank(parts[0]) && !kotlin::is_blank(parts[2]) {
                let definition = kotlin::take(kotlin::trim(parts[2]), 400).into_owned();
                entries
                    .entry(kotlin::trim(parts[0]).to_lowercase())
                    .or_insert((kotlin::trim(parts[1]).to_owned(), definition));
            }
        }
        Self { entries }
    }

    /// The part of speech and definition of `word` or a plainer form of it.
    pub fn look_up(&self, word: &str) -> Option<&(String, String)> {
        let w = word.to_lowercase().replace('’', "'");
        forms(&w).iter().find_map(|f| self.entries.get(f))
    }
}

/// The word and the plainer forms it may be listed under: "lanterns" → "lantern", "glowed" → "glow".
fn forms(w: &str) -> Vec<String> {
    let units = u(w);
    let n = units.len();
    let ends = |s: &str| units.ends_with(&u(s));
    let cut = |k: usize, add: &str| format!("{}{add}", string(&units[..n - k]));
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

/// `wordInBook`: how often the word comes up, its first chapter, and up to five moments, one a chapter.
pub fn word_in_book(scope: &Scope, word: &str) -> (i32, Option<i32>, Vec<WordMoment>) {
    let pattern = bounded_word(word, Case::Unicode);
    let mut count = 0;
    let mut hits: Vec<WordMoment> = Vec::new();
    for p in &scope.passages {
        let found = pattern.find_all(&p.text);
        if found.is_empty() {
            continue;
        }
        count += found.len();
        if hits.iter().any(|h| h.chapter == p.chapter) {
            continue;
        }
        let text = &p.text;
        let at = found[0].start;
        let start = match last_index_of_any(text, ".!?\n", at.saturating_sub(1)) {
            Some(i) if i < at => i + 1,
            _ => 0,
        };
        let stop = index_of_any(text, ".!?\n", at).map_or(text.len(), |i| i + 1);
        let mut from = start;
        while from < stop && crate::reading::unit_is_whitespace(text[from]) {
            from += 1;
        }
        let line = trim(&text[from..stop]);
        let shown = if line.len() <= 160 {
            line.to_vec()
        } else {
            let mut cut = trim_end(take(line, 157)).to_vec();
            cut.push(0x2026);
            cut
        };
        let begin = p.start + int(from);
        hits.push(WordMoment {
            chapter: p.chapter,
            quote: string(&shown),
            href: p.href.clone(),
            start: begin,
            end: begin + int(line.len().min(stop - from)),
        });
    }
    let first = hits.first().map(|h| h.chapter);
    let moments = if hits.len() <= 5 {
        hits
    } else {
        #[allow(clippy::cast_precision_loss, reason = "a small count")]
        let step = (hits.len() - 1) as f64 / 4.0;
        let mut picked: Vec<WordMoment> = Vec::new();
        for i in 0..5 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Kotlin's toInt() of a small index"
            )]
            let m = &hits[(f64::from(i) * step) as usize];
            if !picked.contains(m) {
                picked.push(m.clone());
            }
        }
        picked
    };
    (int(count), first, moments)
}

/// `wordAt`: the word under `at` and the sentence around it, both inclusive ranges; `None` off a word.
fn word_at(text: &[u16], at: usize) -> Option<((usize, usize), (usize, usize))> {
    if text.is_empty() {
        return None;
    }
    let i = at.min(text.len() - 1);
    let in_word = |c: u16| kotlin::unit_is_letter_or_digit(c) || c == 0x27 || c == 0x2019 || c == 0x2D;
    let letter = |c: u16| kotlin::unit_is_letter(c);
    if !letter(text[i]) {
        return None;
    }
    let (mut a, mut b) = (i, i);
    while a > 0 && in_word(text[a - 1]) {
        a -= 1;
    }
    while b < text.len() - 1 && in_word(text[b + 1]) {
        b += 1;
    }
    while a < b && !letter(text[a]) {
        a += 1;
    }
    while b > a && !letter(text[b]) {
        b -= 1;
    }
    let s = match last_index_of_any(text, ".!?\n", a.saturating_sub(1)) {
        Some(x) if x < a => x + 1,
        _ => 0,
    };
    let e = index_of_any(text, ".!?\n", b).unwrap_or(text.len() - 1);
    Some(((a, b), (s, e)))
}

/// `confirmedSentence`: the sentence of confirmed reading the word sits in, or `None`.
fn confirmed_sentence(scope: &Scope, edition: Option<&str>, input: &WordInput, word: &str) -> Option<String> {
    scope.up_to?;
    let w = u(word);
    let Some(at) = &input.location else {
        let hint = input.sentence.as_deref().map(kotlin::trim).filter(|h| !h.is_empty());
        let Some(hint) = hint else { return Some(word.to_owned()) };
        let hint = u(hint);
        if hint.len() > 400 {
            return None;
        }
        let index = bounded_word(word, Case::Exact).find(&hint, 0)?.start;
        for p in &scope.passages {
            let Some(pos) = index_of(&p.text, &hint) else { continue };
            let Some(((a, b), (s, e))) = word_at(&p.text, pos + index) else {
                continue;
            };
            let resolved = trim(&p.text[s..=e]);
            if p.text[a..=b] == *w && resolved == hint.as_slice() {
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
    if !crate::reading::anchor::valid_offsets(&p.text, from, to) {
        return None;
    }
    let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
    let ((a, b), (s, e)) = word_at(&p.text, from)?;
    if a != from || b + 1 != to || p.text[a..=b] != *w {
        return None;
    }
    let text = squeeze(trim(&p.text[s..=e]));
    Some(if text.len() <= 400 {
        string(&text)
    } else {
        word.to_owned()
    })
}

const MISSING_CONTEXT: &str = "This word isn’t in the synced passage yet. Reopen it after your reading position syncs.";

/// The failures a lookup never turns into a reason: they end the request.
const RETHROWN: [&str; 5] = [
    "intelligence_conflict",
    "provider_grant_required",
    "sign_in_required",
    "invalid_question",
    "ai_task_stopped",
];

/// A lookup under way.
#[derive(Debug, Clone)]
pub struct Lookup {
    pub out: WordLookup,
    word: String,
    sentence: Option<String>,
    language: Option<&'static str>,
    ask_define: bool,
}

impl Lookup {
    /// Everything that needs no model. `model` says whether a model answers for this reader; `edition` is the
    /// scope's. `Err` is `invalid_word`.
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
            translate_to: input.translate_to.clone(),
            translation: None,
            sentence_translation: None,
            translate_reason: None,
            needs_account: false,
            up_to: scope.up_to,
            count,
            first_chapter: first,
            moments,
        };
        let mut ask_define = false;
        if input.define {
            if let Some((pos, definition)) = dictionary.and_then(|d| d.look_up(&word)) {
                out.part_of_speech = Some(pos.clone()).filter(|p| !kotlin::is_blank(p));
                out.definition = Some(definition.clone());
                out.defined_by = Some("dictionary".into());
            } else if !model {
                out.define_reason =
                    Some("Defining words needs an AI account. Connect one and choose it for Word.".into());
                out.needs_account = true;
            } else if sentence.is_none() {
                out.define_reason = Some(MISSING_CONTEXT.into());
            } else {
                ask_define = true;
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

    /// The word and sentence to ask a model to define, if one is to be asked.
    pub fn define(&self) -> Option<(&str, &str)> {
        self.ask_define
            .then(|| (self.word.as_str(), self.sentence.as_deref().unwrap_or_default()))
    }

    /// The model's definition, or the failure's reason. `Err` ends the lookup.
    pub fn defined(&mut self, reply: Result<WordDraft, String>) -> Result<(), String> {
        match reply {
            Ok(d) => match clean_line(&d.definition, 240) {
                None => self.out.define_reason = Some("Your server's AI couldn't define this word.".into()),
                Some(definition) => {
                    self.out.part_of_speech = clean_line(&d.part_of_speech, 20).map(|p| string(&lower(&u(&p))));
                    self.out.definition = Some(definition);
                    self.out.defined_by = Some("model".into());
                }
            },
            Err(reason) if RETHROWN.contains(&reason.as_str()) => return Err(reason),
            Err(reason) => {
                self.out.define_reason = Some(if reason == "local_provider_busy" {
                    "Your server's AI is busy. Try again in a moment.".into()
                } else {
                    "Your server's AI isn't answering right now, so it can't define words.".into()
                });
            }
        }
        Ok(())
    }

    /// The word, sentence and language to ask a model to translate into, if one is to be asked; a translation that
    /// can't be asked has its reason set here.
    pub fn translate(&mut self, model: bool) -> Option<(String, String, &'static str)> {
        let language = self.language?;
        if !model {
            self.out.translate_reason =
                Some("Translating needs an AI account. Connect one and choose it for Word.".into());
            self.out.needs_account = true;
            return None;
        }
        let Some(sentence) = self.sentence.clone() else {
            self.out.translate_reason = Some(MISSING_CONTEXT.into());
            return None;
        };
        Some((self.word.clone(), sentence, language))
    }

    /// The model's translation, or the failure's reason. `Err` ends the lookup.
    pub fn translated(&mut self, reply: Result<WordDraft, String>) -> Result<(), String> {
        match reply {
            Ok(t) => match clean_line(&t.translation, 80) {
                None => self.out.translate_reason = Some("Your server's AI couldn't translate this word.".into()),
                Some(translation) => {
                    self.out.translation = Some(translation);
                    self.out.sentence_translation =
                        clean_line(&t.sentence, 480).filter(|_| self.sentence.as_deref() != Some(self.word.as_str()));
                }
            },
            Err(reason) if RETHROWN.contains(&reason.as_str()) => return Err(reason),
            Err(reason) => {
                self.out.translate_reason = Some(if reason == "local_provider_busy" {
                    "Your server's AI is busy. Try again in a moment.".into()
                } else {
                    "Your server's AI isn't answering right now, so it can't translate.".into()
                });
            }
        }
        Ok(())
    }
}
