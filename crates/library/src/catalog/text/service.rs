use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::text::Text<Sqlite> for crate::Library {
    #[inline]
    fn genres(raw: &[String]) -> Vec<String> {
        super::genres(raw)
    }

    #[inline]
    fn plain_text(html: &str) -> String {
        super::plain_text(html)
    }
}
