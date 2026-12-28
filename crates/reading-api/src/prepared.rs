use wordperch_core::db::Db;

pub const REUSABLE_TEXT_VERSIONS: [&str; 3] = ["wp-epub-text-1", "wp-kepub-1", "wp-fb2-1"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub href: String,
    pub text: String,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct Contents<'a> {
    pub sections: &'a [Section],
    pub blocks: &'a [wordperch_content::blocks::Block],
    pub metadata: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Carried {
    pub moved: i32,
    pub lost_place: bool,
    pub elsewhere: Option<Elsewhere>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Elsewhere {
    pub href: String,
    pub offset: i32,
}

impl Carried {
    #[must_use]
    pub fn place_notice(&self) -> Option<String> {
        self.lost_place.then(|| "another_edition".to_owned())
    }
}

pub trait Prepared<D: Db> {
    fn prepared_from(db: &D::Conn, book: &str, digest: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn store(
        db: &D::Conn,
        id: &str,
        book: &str,
        digest: &str,
        version: &str,
        contents: &Contents<'_>,
    ) -> Result<String, D::Failure>;
    fn has_pages(db: &D::Conn, edition: &str) -> Result<bool, D::Failure>;
    fn keep_pages(db: &D::Conn, edition: &str, starts: &[(String, usize)]) -> Result<(), D::Failure>;
    fn carry_over(
        db: &D::Conn,
        principal: &str,
        book: &str,
        edition: &str,
        now: i64,
        opening: bool,
    ) -> Result<i32, D::Failure>;
    fn carry_places(db: &D::Conn, principal: &str, book: &str, edition: &str) -> Result<Carried, D::Failure>;
    fn settled(db: &D::Conn, principal: &str, book: &str, edition: &str) -> Result<bool, D::Failure>;
    fn opened_again(db: &D::Conn, principal: &str, book: &str, edition: &str, now: i64) -> Result<(), D::Failure>;
}
