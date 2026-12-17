//! The JVM behaviour the Kotlin server's book formats depend on, ported so the Rust server stores the same text.
//! Each part is checked against vectors recorded on JDK 17 in `tests/fixtures/formats/java-*.json`.

mod bignum;
pub mod chars;
pub mod collections;
pub mod float;
pub mod text;
pub mod uri;
