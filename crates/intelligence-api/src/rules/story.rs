use super::numbers::says_a_chapter;
use super::scope::Passage;
use super::text::string;

const LONGEST_HEADING: usize = 80;

const AROUND: &[&str] = &[
    "preface",
    "foreword",
    "introduction",
    "copyright",
    "license",
    "licence",
    "acknowledgments",
    "acknowledgements",
    "dedication",
    "bibliography",
    "about the author",
    "about the authors",
    "author's note",
    "editor's note",
    "publisher's note",
    "translator's note",
    "note on the text",
    "a note on the text",
    "prefacio",
    "introducción",
    "derechos de autor",
    "créditos",
    "licencia",
    "agradecimientos",
    "dedicatoria",
    "bibliografía",
    "sobre el autor",
    "sobre la autora",
    "nota del autor",
    "nota de la autora",
    "nota del editor",
    "nota de la editora",
    "nota del traductor",
    "nota de la traductora",
];
const AROUND_WITH_MORE: &[&str] = &["preface to ", "the full project gutenberg", "prefacio a "];

fn heading(passage: &Passage) -> Option<String> {
    (passage.text.len() <= LONGEST_HEADING).then(|| {
        let words = string(&passage.text).to_lowercase().replace('’', "'");
        let mark = |c: char| c.is_whitespace() || matches!(c, '.' | ':' | '*' | '_' | '—' | '–' | '-');
        words.trim_matches(mark).to_owned()
    })
}

fn around(passage: &Passage) -> bool {
    heading(passage).is_some_and(|words| {
        AROUND.contains(&words.as_str()) || AROUND_WITH_MORE.iter().any(|start| words.starts_with(start))
    })
}

fn signed(passage: &Passage) -> bool {
    heading(passage).is_some_and(|words| words.starts_with("by ") || words.starts_with("por "))
}

fn opens_text(own: &Passage, after: &[Passage]) -> bool {
    let mut after = after.iter().filter(|next| !signed(next));
    after
        .next()
        .is_none_or(|next| next.href != own.href || next.text.len() > LONGEST_HEADING)
}

pub(super) fn story(passages: Vec<Passage>) -> Vec<Passage> {
    let mut outside: Option<&str> = None;
    let mut kept = Vec::with_capacity(passages.len());
    for (at, passage) in passages.iter().enumerate() {
        if outside.is_some_and(|href| href != passage.href) || heading(passage).is_some_and(|own| says_a_chapter(&own))
        {
            outside = None;
        }
        if around(passage) && opens_text(passage, passages.get(at + 1..).unwrap_or_default()) {
            outside = Some(&passage.href);
        }
        kept.push(outside.is_none());
    }
    let mut kept = kept.into_iter();
    let mut passages = passages;
    passages.retain(|_| kept.next().unwrap_or(true));
    passages
}

#[cfg(test)]
mod tests;
