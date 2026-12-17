//! The embedded Flyway migrations and Flyway's checksum.

use std::cmp::Ordering;
use std::fmt;
use std::sync::OnceLock;

use crate::error::SchemaError;

/// One migration file as `build.rs` found it.
struct EmbeddedFile {
    script: &'static str,
    version: &'static [u64],
    version_text: &'static str,
    description: &'static str,
    transactional: bool,
    sql: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

/// A Flyway schema version such as `84` or `1.2`. Versions compare part by part, and trailing zero parts don't
/// count, so `1.0` equals `1`, as in Flyway.
#[derive(Clone, Debug)]
pub struct SchemaVersion {
    parts: Vec<u64>,
    text: String,
}

impl SchemaVersion {
    /// Reads a version as `flyway_schema_history.version` stores it: numbers separated by dots.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        let parts = text
            .split('.')
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| SchemaError::Version(text.to_owned()))?;
        Ok(Self {
            parts,
            text: text.to_owned(),
        })
    }

    /// The version as Flyway writes it.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    fn significant(&self) -> &[u64] {
        let end = self.parts.iter().rposition(|part| *part != 0).map_or(0, |at| at + 1);
        &self.parts[..end]
    }
}

impl PartialEq for SchemaVersion {
    fn eq(&self, other: &Self) -> bool {
        self.significant() == other.significant()
    }
}

impl Eq for SchemaVersion {}

impl PartialOrd for SchemaVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SchemaVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.significant().cmp(other.significant())
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A versioned SQL migration this build carries, from `services/server/src/main/resources/db/migration`.
#[derive(Debug)]
pub struct Migration {
    /// Its version, from the file name.
    pub version: SchemaVersion,
    /// Flyway's description: the file name after `__`, with spaces for underscores.
    pub description: &'static str,
    /// The file name, as Flyway records it in `script`.
    pub script: &'static str,
    /// The SQL, unchanged.
    pub sql: &'static str,
    /// False when its `.sql.conf` sets `executeInTransaction=false`.
    pub transactional: bool,
    /// Flyway's checksum of the file, as [`checksum`] computes it.
    pub checksum: i32,
}

/// Every migration this build carries, in version order.
pub fn migrations() -> &'static [Migration] {
    static MIGRATIONS: OnceLock<Vec<Migration>> = OnceLock::new();
    MIGRATIONS.get_or_init(|| {
        FILES
            .iter()
            .map(|file| Migration {
                version: SchemaVersion {
                    parts: file.version.to_vec(),
                    text: file.version_text.to_owned(),
                },
                description: file.description,
                script: file.script,
                sql: file.sql,
                transactional: file.transactional,
                checksum: checksum(file.sql),
            })
            .collect()
    })
}

/// Flyway's checksum of a SQL migration (Flyway 13, `ChecksumCalculator`).
///
/// Flyway reads the file line by line with Java's `BufferedReader.readLine`, which ends a line at `\n`, `\r` or
/// `\r\n` and drops the terminator, removes a byte order mark from the start of the first line, and feeds each
/// line's UTF-8 bytes to one CRC32. Empty lines add nothing, so this is the CRC32 of the file without its line
/// terminators and leading byte order mark. Java's `(int) crc32.getValue()` keeps the low 32 bits as a signed
/// integer, which is how the history stores it.
pub fn checksum(sql: &str) -> i32 {
    let mut crc = crc32fast::Hasher::new();
    let text = sql.strip_prefix('\u{feff}').unwrap_or(sql);
    for line in text.split(['\r', '\n']) {
        crc.update(line.as_bytes());
    }
    crc.finalize().cast_signed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_terminators_and_a_leading_bom_do_not_count() {
        let plain = checksum("CREATE TABLE a(b);\nSELECT 1;\n");
        assert_eq!(plain, checksum("\u{feff}CREATE TABLE a(b);\r\nSELECT 1;"));
        assert_eq!(plain, checksum("CREATE TABLE a(b);\r\rSELECT 1;\n\n"));
        assert_ne!(plain, checksum("CREATE TABLE a(b); SELECT 1;"));
        // Only the first line's mark is removed, as in Flyway.
        assert_ne!(plain, checksum("CREATE TABLE a(b);\n\u{feff}SELECT 1;"));
    }

    #[test]
    fn the_checksum_is_crc32_read_as_a_signed_integer() {
        // CRC32("123456789") is 0xCBF43926, the standard check value.
        assert_eq!(checksum("123456789"), 0xCBF4_3926_u32.cast_signed());
        assert!(checksum("123456789") < 0);
    }

    #[test]
    fn versions_compare_by_number_and_ignore_trailing_zeros() -> Result<(), SchemaError> {
        let v = |text| SchemaVersion::parse(text);
        assert!(v("9")? < v("10")?);
        assert_eq!(v("1.0")?, v("1")?);
        assert!(v("1.1")? > v("1")?);
        assert!(SchemaVersion::parse("1a").is_err());
        Ok(())
    }

    #[test]
    fn the_migrations_are_embedded_in_order() {
        let all = migrations();
        assert!(all.len() >= 81, "{} migrations", all.len());
        assert!(all.windows(2).all(|pair| pair[0].version < pair[1].version));
        let non_transactional: Vec<_> = all
            .iter()
            .filter(|m| !m.transactional)
            .map(|m| m.version.as_str())
            .collect();
        assert_eq!(non_transactional, ["8", "33", "55", "62", "78"]);
    }
}
