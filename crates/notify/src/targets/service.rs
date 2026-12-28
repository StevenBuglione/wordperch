use super::{Event, Note, Outcome, Path, PathBuf, Record};
use wordperch_store::Sqlite;

impl wordperch_notify_api::targets::Targets<Sqlite> for crate::Notify {
    #[inline]
    fn sample(
        kind: &str,
        now: i64,
        language: wordperch_core::language::Language,
    ) -> Result<Event, wordperch_store::Error> {
        super::sample(kind, now, language)
    }

    #[inline]
    fn cap(text: &str, limit: usize) -> String {
        super::cap(text, limit)
    }

    #[inline]
    fn webhook(
        record: &Record,
        event: &Event,
        secret: impl FnOnce() -> Option<String> + Send,
        allow_private: bool,
        now: i64,
    ) -> impl ::core::future::Future<Output = Result<Outcome, &'static str>> + Send {
        super::webhook(record, event, secret, allow_private, now)
    }

    #[inline]
    fn readwise(
        event: &Event,
        token: impl FnOnce() -> Option<String> + Send,
        base: &str,
    ) -> impl ::core::future::Future<Output = Outcome> + Send {
        super::readwise(event, token, base)
    }

    #[inline]
    fn readwise_test(
        token: impl FnOnce() -> Option<String> + Send,
        base: &str,
    ) -> impl ::core::future::Future<Output = Outcome> + Send {
        super::readwise_test(token, base)
    }

    #[inline]
    fn markdown_folder(root: Option<&Path>, record: &Record) -> Option<PathBuf> {
        super::markdown_folder(root, record)
    }

    #[inline]
    fn lists_notes(record: &Record) -> bool {
        super::lists_notes(record)
    }

    #[inline]
    fn chosen_notes(record: &Record, notes: Vec<Note>) -> Vec<Note> {
        super::chosen_notes(record, notes)
    }

    #[inline]
    fn write_markdown(
        folder: &Path,
        event: &Event,
        notes: &[Note],
        finished: Option<i64>,
        now: i64,
    ) -> std::io::Result<Outcome> {
        super::write_markdown(folder, event, notes, finished, now)
    }

    #[inline]
    fn markdown_test(folder: Option<PathBuf>) -> Outcome {
        super::markdown_test(folder)
    }
}
