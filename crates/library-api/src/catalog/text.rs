use wordperch_core::db::Db;

pub const WHOLE_SERIES: &str = "0";

pub trait Text<D: Db> {
    fn genre_name(raw: &str) -> Option<String>;
    fn plain_text(html: &str) -> String;
}
