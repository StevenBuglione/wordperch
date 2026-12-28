use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::language::Language;
use wordperch_library_api::notes::called_in;
use wordperch_store::CachedReads as _;

pub(crate) struct Called<'a> {
    db: &'a Connection,
    language: Language,
}

impl<'a> Called<'a> {
    pub(crate) fn new(db: &'a Connection) -> Self {
        Self::in_language(db, Language::English)
    }

    pub(crate) fn in_language(db: &'a Connection, language: Language) -> Self {
        Self { db, language }
    }

    pub(crate) fn at(&self, edition: &str, href: &str, offset: i32) -> rusqlite::Result<Option<String>> {
        let listed: Option<(Option<i32>, Option<String>)> = self
            .db
            .query_row_cached(
                "SELECT number, title FROM reading_chapter WHERE edition_id=? AND href=? AND utf16_offset<=?
                 ORDER BY utf16_offset DESC LIMIT 1",
                params![edition, href, offset],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(listed.and_then(|(number, title)| called_in(self.language, number, title.as_deref())))
    }

    pub(crate) fn within(&self, edition: &str, href: &str) -> rusqlite::Result<Vec<String>> {
        let mut select = self.db.prepare_cached(
            "SELECT number, title FROM reading_chapter WHERE edition_id=? AND href=? ORDER BY utf16_offset",
        )?;
        let listed = select.query_map([edition, href], |r| {
            Ok(called_in(
                self.language,
                r.get(0)?,
                r.get::<_, Option<String>>(1)?.as_deref(),
            ))
        })?;
        let listed: Vec<Option<String>> = listed.collect::<rusqlite::Result<_>>()?;
        Ok(listed.into_iter().flatten().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_said_once_and_a_bare_number_is_a_chapter() {
        for (number, title, said) in [
            (
                Some(7),
                Some("Chapter 7: The Oiled Gate"),
                Some("Chapter 7: The Oiled Gate"),
            ),
            (Some(7), Some("7. The Oiled Gate"), Some("7. The Oiled Gate")),
            (Some(7), Some(" VII. "), Some("Chapter 7")),
            (Some(7), Some("7"), Some("Chapter 7")),
            (Some(7), None, Some("Chapter 7")),
            (None, Some("Prologue"), Some("Prologue")),
            (None, Some("  "), None),
            (None, None, None),
        ] {
            assert_eq!(
                called_in(Language::English, number, title).as_deref(),
                said,
                "{number:?} {title:?}"
            );
        }
    }
}
