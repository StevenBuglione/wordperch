use serde_json::{Value, json};

use super::super::scope::{Passage, Scope};
use super::super::text::{int, string, u};
use super::{Told, UNTRUSTED, cut, laid_out, many, place, size, start_near, unnumbered};
use wordperch_core::reading::Failure;
use wordperch_core::utf16;

const MATCHES: usize = 20;
const SNIPPET: usize = 240;
const MOST_TERMS: usize = 12;

struct Word {
    at: usize,
    text: String,
}

fn words(text: &[u16]) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let (mut at, mut open) = (0, false);
    for c in char::decode_utf16(text.iter().copied()) {
        let (c, width) = c.map_or(('\u{FFFD}', 1), |c| (c, c.len_utf16()));
        let inside = utf16::is_letter(c) || utf16::is_number(c);
        if inside && !open {
            out.push(Word {
                at,
                text: String::new(),
            });
        }
        if inside && let Some(word) = out.last_mut() {
            word.text.extend(c.to_lowercase());
        }
        open = inside;
        at += width;
    }
    out
}

fn phrases(words: &[Word], phrase: &[String]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(here) = words.get(from..from + phrase.len()) {
        if here.iter().map(|word| &word.text).eq(phrase) {
            found.extend(here.first().map(|word| word.at));
            from += phrase.len();
        } else {
            from += 1;
        }
    }
    found
}

struct Match<'a> {
    passage: &'a Passage,
    laid: usize,
    at: usize,
}

fn matches<'a>(scope: &'a Scope, terms: &[Vec<String>]) -> (&'static str, Vec<Match<'a>>) {
    let phrase = terms.concat();
    let mut exact = Vec::new();
    let mut together = Vec::new();
    for (laid, passage) in laid_out(scope) {
        let words = words(&passage.text);
        exact.extend(
            phrases(&words, &phrase)
                .into_iter()
                .map(|at| Match { passage, laid, at }),
        );
        let firsts: Option<Vec<usize>> = terms
            .iter()
            .map(|term| phrases(&words, term).first().copied())
            .collect();
        if let Some(&at) = firsts.as_ref().and_then(|firsts| firsts.first()) {
            together.push(Match { passage, laid, at });
        }
    }
    if exact.is_empty() && terms.len() > 1 {
        ("all words", together)
    } else {
        ("phrase", exact)
    }
}

pub fn search(scope: &Scope, query: &str, room: i32) -> Result<Told, Failure> {
    place(scope)?;
    let terms: Vec<Vec<String>> = query
        .split(utf16::is_whitespace)
        .map(|term| words(&u(term)).into_iter().map(|word| word.text).collect())
        .filter(|term: &Vec<String>| !term.is_empty())
        .collect();
    if terms.is_empty() || terms.len() > MOST_TERMS {
        return Err(Failure("invalid_query"));
    }
    let (mode, found) = matches(scope, &terms);
    let mut left = room - 300 - unnumbered(scope) - size(&query.into());
    let mut shown: Vec<Value> = Vec::new();
    for one in found.iter().take(MATCHES) {
        let text = &one.passage.text;
        let start = start_near(text, one.at.saturating_sub(SNIPPET / 3));
        let snippet = text.get(start..cut(text, start, SNIPPET)).unwrap_or_default();
        let listed = json!({
            "chapter": one.passage.chapter,
            "offset": int(one.laid + one.at),
            "snippet": string(snippet),
        });
        left -= size(&listed) + 1;
        if left < 0 {
            break;
        }
        shown.push(listed);
    }
    if shown.is_empty() && !found.is_empty() {
        return Err(Failure("turn_budget_used"));
    }
    let total = int(found.len());
    let count = int(shown.len());
    let mut json = json!({
        "query": query, "mode": mode, "total": total, "matches": shown, "more": total > count,
    });
    if count > 0 {
        super::put(&mut json, "untrusted", UNTRUSTED.into());
        super::put_unnumbered(&mut json, scope);
    }
    Ok(Told {
        json,
        count,
        summary: if total == 0 {
            "No matches".to_owned()
        } else {
            many(total, "match", "matches")
        },
    })
}
