use std::collections::HashSet;

use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_core::utf16;

use super::{Candidate, Kind, id_of, mentions, tags};
use crate::notes::{self, Note};

type Passage<'a> = (&'a str, &'a str, &'a str);

fn beside(shared: bool, chapter: Option<i32>, language: Language) -> String {
    let said = if shared {
        language.pick(
            "Both notes are on the same passage",
            "Las dos notas están en el mismo pasaje",
        )
    } else {
        language.pick(
            "These notes are on passages that follow each other",
            "Estas notas están en pasajes seguidos",
        )
    };
    chapter.map_or_else(
        || format!("{said}."),
        |chapter| format!("{said} {} {chapter}.", language.pick("in Chapter", "en el capítulo")),
    )
}

fn tagged_so(tag: &str, count: usize, language: Language) -> String {
    let word = tag.replace('-', " ");
    match language {
        Language::English => {
            format!("It mentions \u{201c}{word}\u{201d}, and {count} of your notes are tagged #{tag}.")
        }
        Language::Spanish => {
            format!("Menciona \u{ab}{word}\u{bb}, y {count} de tus notas llevan la etiqueta #{tag}.")
        }
    }
}

pub(super) fn merges(
    db: &Connection,
    principal: &str,
    all: &[(Note, String)],
    used: &mut HashSet<String>,
    out: &mut Vec<Candidate>,
    language: Language,
) -> rusqlite::Result<()> {
    let mut groups: Vec<(Passage<'_>, Vec<&(Note, String)>)> = Vec::new();
    for pair in all {
        let key = (pair.0.book_id.as_str(), pair.1.as_str(), pair.0.href.as_str());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.push(pair),
            None => groups.push((key, vec![pair])),
        }
    }
    for ((_, edition, href), mut group) in groups {
        group.sort_by_key(|(n, _)| n.start);
        let mut section: Option<Vec<u16>> = None;
        for pair in group.windows(2) {
            let [first, second] = pair else { continue };
            let (a, a_edition) = (&first.0, &first.1);
            let b = &second.0;
            if used.contains(&a.id) || used.contains(&b.id) || a.end.max(b.end) - a.start > 4000 {
                continue;
            }
            if b.start > a.end && !touching(db, &mut section, (edition, href), a, b)? {
                continue;
            }
            if !utf16::is_blank(&a.body)
                && !utf16::is_blank(&b.body)
                && utf16::utf16_len(&a.body) + utf16::utf16_len(&b.body) > 7800
            {
                continue;
            }
            let revisions = (a.revision.to_string(), b.revision.to_string());
            let reason = beside(b.start < a.end, a.chapter, language);
            out.push(Candidate {
                id: id_of(principal, &["merge", &a.id, &revisions.0, &b.id, &revisions.1]),
                kind: Kind::Merge,
                note: a.clone(),
                edition: a_edition.clone(),
                other: Some(b.clone()),
                value: None,
                reason,
            });
            used.insert(a.id.clone());
            used.insert(b.id.clone());
        }
    }
    Ok(())
}

fn touching(
    db: &Connection,
    section: &mut Option<Vec<u16>>,
    (edition, href): (&str, &str),
    a: &Note,
    b: &Note,
) -> rusqlite::Result<bool> {
    if section.is_none() {
        *section = Some(
            notes::section(db, edition, href)?
                .unwrap_or_default()
                .encode_utf16()
                .collect(),
        );
    }
    let text = section.as_deref().unwrap_or_default();
    let between = usize::try_from(a.end).ok().zip(usize::try_from(b.start).ok());
    Ok(between.is_some_and(|(from, to)| {
        to <= text.len()
            && text
                .get(from..to)
                .is_some_and(|gap| !gap.iter().any(|&u| utf16::unit_is_letter_or_digit(u)))
    }))
}

pub(super) fn tagging(
    principal: &str,
    all: &[(Note, String)],
    used: &HashSet<String>,
    out: &mut Vec<Candidate>,
    language: Language,
) {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (n, _) in all {
        for tag in tags(&n.body) {
            match counts.iter_mut().find(|(t, _)| *t == tag) {
                Some((_, count)) => *count += 1,
                None => counts.push((tag, 1)),
            }
        }
    }
    counts.retain(|(_, count)| *count >= 2);
    if counts.is_empty() {
        return;
    }
    for (n, edition) in all {
        if used.contains(&n.id) {
            continue;
        }
        let has = tags(&n.body);
        let mut best: Option<&(String, usize)> = None;
        for entry in counts.iter().filter(|(t, _)| !has.contains(t) && mentions(n, t)) {
            if best.is_none_or(|b| entry.1 > b.1) {
                best = Some(entry);
            }
        }
        let Some((tag, count)) = best else { continue };
        let reason = tagged_so(tag, *count, language);
        out.push(Candidate {
            id: id_of(principal, &["tag", &n.id, &n.revision.to_string(), tag]),
            kind: Kind::Tag,
            note: n.clone(),
            edition: edition.clone(),
            other: None,
            value: Some(tag.clone()),
            reason,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_said_in_the_readers_language() {
        assert_eq!(
            beside(true, Some(4), Language::English),
            "Both notes are on the same passage in Chapter 4."
        );
        assert_eq!(
            beside(false, None, Language::English),
            "These notes are on passages that follow each other."
        );
        assert_eq!(
            beside(false, Some(4), Language::Spanish),
            "Estas notas están en pasajes seguidos en el capítulo 4."
        );
        assert_eq!(
            tagged_so("sea-lore", 3, Language::English),
            "It mentions \u{201c}sea lore\u{201d}, and 3 of your notes are tagged #sea-lore."
        );
        assert_eq!(
            tagged_so("sea-lore", 3, Language::Spanish),
            "Menciona \u{ab}sea lore\u{bb}, y 3 de tus notas llevan la etiqueta #sea-lore."
        );
    }
}
