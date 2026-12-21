use std::cmp::Ordering;
use std::fmt;
use std::sync::OnceLock;

use crate::error::SchemaError;

struct EmbeddedFile {
    script: &'static str,
    version: &'static [u64],
    version_text: &'static str,
    description: &'static str,
    transactional: bool,
    sql: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

#[derive(Clone, Debug)]
pub struct SchemaVersion {
    parts: Vec<u64>,
    text: String,
}

impl SchemaVersion {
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

    pub fn as_str(&self) -> &str {
        &self.text
    }

    fn significant(&self) -> &[u64] {
        let mut significant = self.parts.as_slice();
        while let [rest @ .., 0] = significant {
            significant = rest;
        }
        significant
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

#[derive(Debug)]
pub struct Migration {
    pub version: SchemaVersion,
    pub description: &'static str,
    pub script: &'static str,
    pub sql: &'static str,
    pub transactional: bool,
    pub checksum: i32,
}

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
        assert_ne!(plain, checksum("CREATE TABLE a(b);\n\u{feff}SELECT 1;"));
    }

    #[test]
    fn the_checksum_is_crc32_read_as_a_signed_integer() {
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
        assert!(all.len() >= 82, "{} migrations", all.len());
        assert!(all.windows(2).all(|pair| pair[0].version < pair[1].version));
        let non_transactional: Vec<_> = all
            .iter()
            .filter(|m| !m.transactional)
            .map(|m| m.version.as_str())
            .collect();
        assert_eq!(non_transactional, ["8", "33", "55", "62", "78", "85"]);
    }
}
