use serde::Serialize;
use wordperch_core::db::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDescriptor {
    pub id: String,
    pub href: String,
    pub spine_index: i32,
    pub start: i32,
    pub end: i32,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub edition_id: String,
    pub source_sha256: String,
    pub text_version: String,
    pub blocks: Vec<BlockDescriptor>,
}

#[derive(Debug, Serialize)]
pub struct TextBlock {
    pub descriptor: BlockDescriptor,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Publication {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationExport {
    pub format: &'static str,
    pub source_sha256: String,
    pub text_version: String,
    pub publication: Publication,
}

#[derive(Debug)]
pub enum Metadata {
    Found(PublicationExport),
    None,
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub href: String,
    pub text: String,
    pub sha256: String,
}

pub trait Edition<D: Db> {
    fn source(db: &D::Conn, edition: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn series(db: &D::Conn, edition: &str) -> Result<Option<String>, D::Failure>;
    fn series_with(db: &D::Conn, digest: &str) -> Result<Vec<String>, D::Failure>;
    fn series_digests(db: &D::Conn, series: &str) -> Result<Vec<String>, D::Failure>;
    fn fields(db: &D::Conn, edition: &str) -> Result<Option<String>, D::Failure>;
    fn resource_lengths(db: &D::Conn, edition: &str) -> Result<Vec<(String, i32)>, D::Failure>;
    fn resource_beginnings(db: &D::Conn, edition: &str) -> Result<Vec<(String, String)>, D::Failure>;
    fn resource(db: &D::Conn, edition: &str, href: &str) -> Result<Option<(String, String)>, D::Failure>;
    fn manifest(db: &D::Conn, edition: &str) -> Result<Manifest, D::Failure>;
    fn block(db: &D::Conn, edition: &str, id: &str) -> Result<TextBlock, D::Failure>;
    fn publication(db: &D::Conn, edition: &str) -> Result<Metadata, D::Failure>;
    fn section(db: &D::Conn, edition: &str, href: &str) -> Result<Section, D::Failure>;
}
