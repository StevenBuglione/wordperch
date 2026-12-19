use wordperch_store::Sqlite;

impl wordperch_library_api::catalog::text::Text<Sqlite> for crate::Library {
    #[inline]
    fn genre_name(raw: &str) -> Option<String> {
        super::genre_name(raw)
    }

    #[inline]
    fn plain_text(html: &str) -> String {
        super::plain_text(html)
    }
}
