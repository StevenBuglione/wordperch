use wordperch_core::db::Db;

pub const WHOLE_SERIES: &str = "0";

pub trait Text<D: Db> {
    fn genres(raw: &[String]) -> Vec<String>;
    fn plain_text(html: &str) -> String;
}
