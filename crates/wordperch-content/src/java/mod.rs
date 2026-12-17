//! The JVM behaviour the Kotlin server's book formats depend on, ported so the Rust server stores the same text.
//! Each part is checked against vectors recorded on JDK 17 in `tests/fixtures/formats/java-*.json`.

pub mod base64;
pub mod chars;
pub mod collections;
/// `Float.toString` and `Double.toString` as JDK 17 writes them; shared with the server's JSON in `wordperch-domain`.
pub use wordperch_domain::java::float;
pub mod text;
pub mod uri;
