//! The Java platform rules the stored book formats are defined by, so the server always stores the same text.
//! Each part is checked against vectors recorded on JDK 17 in `tests/fixtures/formats/java-*.json`.

pub mod base64;
pub mod chars;
pub mod collections;
/// `Float.toString` and `Double.toString` as JDK 17 writes them; shared with the server's JSON in `wordperch-domain`.
pub use wordperch_domain::java::float;
pub mod text;
pub mod uri;
