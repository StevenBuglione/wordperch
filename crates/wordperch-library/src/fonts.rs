//! The fonts a reader added (Kotlin `fonts/ReaderFontStore.kt`, `wordperch.reader.ReaderFonts`). Every query names
//! the reader, so no other reader, nor the owner, can reach them. A font is added once
//! [`wordperch_content::fonts::check`] has made it plain OpenType, as Kotlin's `FontFiles` does.

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_content::fonts::Checked;
use wordperch_domain::kotlin;

pub const MAX_FILE_BYTES: i64 = 10 * 1024 * 1024;
pub const MAX_FONTS: i32 = 40;
pub const MAX_TOTAL_BYTES: i64 = 200 * 1024 * 1024;

/// One font file, in `ReaderFont`'s field order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    pub id: String,
    pub family: String,
    pub style: String,
    pub weight: i32,
    pub italic: bool,
    pub variable: bool,
    pub format: String,
    pub file_name: String,
    pub scripts: Vec<String>,
    pub size: i64,
    pub sha256: String,
    pub created_at: i64,
}

/// A reader's fonts, with the limits that apply to them (`ReaderFonts`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fonts {
    pub fonts: Vec<Font>,
    pub max_file_bytes: i64,
    pub max_fonts: i32,
    pub max_total_bytes: i64,
}

/// `FontRename`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub family: String,
}

impl Rename {
    /// Trimmed, 1 to 80 characters, no control characters.
    pub fn valid(&self) -> bool {
        (1..=80).contains(&kotlin::utf16_len(kotlin::trim(&self.family)))
            && !self.family.chars().any(kotlin::is_iso_control)
    }
}

const COLUMNS: &str =
    "id, family, style, weight, italic, variable, format, file_name, scripts, size, sha256, created_at";

fn font(r: &Row<'_>) -> rusqlite::Result<Font> {
    let scripts: String = r.get(8)?;
    Ok(Font {
        id: r.get(0)?,
        family: r.get(1)?,
        style: r.get(2)?,
        weight: r.get(3)?,
        italic: r.get::<_, i64>(4)? == 1,
        variable: r.get::<_, i64>(5)? == 1,
        format: r.get(6)?,
        file_name: r.get(7)?,
        scripts: scripts
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        size: r.get(9)?,
        sha256: r.get(10)?,
        created_at: r.get(11)?,
    })
}

pub fn list(db: &Connection, principal: &str) -> rusqlite::Result<Fonts> {
    let fonts = db
        .prepare(&format!(
            "SELECT {COLUMNS} FROM reader_font WHERE principal_id=? ORDER BY family COLLATE NOCASE, italic, weight, id"
        ))?
        .query_map([principal], font)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Fonts {
        fonts,
        max_file_bytes: MAX_FILE_BYTES,
        max_fonts: MAX_FONTS,
        max_total_bytes: MAX_TOTAL_BYTES,
    })
}

/// The font's plain OpenType bytes and its fingerprint, or `font_not_found`.
pub fn data(db: &Connection, principal: &str, id: &str) -> Result<(Vec<u8>, String)> {
    db.query_row(
        "SELECT data, sha256 FROM reader_font WHERE principal_id=? AND id=?",
        params![principal, id],
        |r| Ok((wordperch_accounts::reader::column_bytes(r.get_ref(0)?), r.get(1)?)),
    )
    .optional()?
    .ok_or(Error::Failure("font_not_found"))
}

/// Renames the typeface `id` belongs to: every one of the reader's files in that family.
pub fn rename(db: &Connection, principal: &str, id: &str, family: &str) -> Result<Fonts> {
    let current = list(db, principal)?
        .fonts
        .into_iter()
        .find(|f| f.id == id)
        .ok_or(Error::Failure("font_not_found"))?;
    db.execute(
        "UPDATE reader_font SET family=? WHERE principal_id=? AND family=?",
        params![kotlin::trim(family), principal, current.family],
    )?;
    Ok(list(db, principal)?)
}

/// Keeps a checked font for the reader (`ReaderFontStore.add`). The same plain font added again is the entry already
/// kept; past 40 fonts or 200 MiB in all it is `font_limit`. The file's name loses control characters and slashes.
pub fn add(db: &Connection, principal: &str, file_name: &str, font: &Checked, now: i64) -> Result<Font> {
    use sha2::Digest as _;
    let sha = wordperch_content::blocks::hex(&sha2::Sha256::digest(&font.sfnt));
    if let Some(kept) = list(db, principal)?.fonts.into_iter().find(|f| f.sha256 == sha) {
        return Ok(kept);
    }
    let (count, total): (i64, i64) = db.query_row(
        "SELECT count(*), coalesce(sum(size), 0) FROM reader_font WHERE principal_id=?",
        [principal],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let size = i64::try_from(font.sfnt.len()).unwrap_or(i64::MAX);
    if count >= i64::from(MAX_FONTS) || total.saturating_add(size) > MAX_TOTAL_BYTES {
        return Err(Error::Failure("font_limit"));
    }
    let id = crate::random_id("font-")?;
    let name = file_name.replace(|c: char| c.is_ascii_control() || c == '/' || c == '\\', "");
    let name = kotlin::take(kotlin::trim(&name), 200);
    let name = if name.is_empty() { "font" } else { &name };
    db.execute(
        "INSERT INTO reader_font(id, principal_id, family, style, weight, italic, variable, format, file_name, scripts, \
         size, sha256, data, created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            id,
            principal,
            font.family,
            font.style,
            font.weight,
            i64::from(font.italic),
            i64::from(font.variable),
            font.format,
            name,
            font.scripts.join(","),
            size,
            sha,
            font.sfnt,
            now
        ],
    )?;
    list(db, principal)?
        .fonts
        .into_iter()
        .find(|f| f.id == id)
        .ok_or(Error::Internal("the font just added is missing"))
}

pub fn remove(db: &Connection, principal: &str, id: &str) -> Result<()> {
    let removed = db.execute(
        "DELETE FROM reader_font WHERE principal_id=? AND id=?",
        params![principal, id],
    )?;
    if removed == 0 {
        return Err(Error::Failure("font_not_found"));
    }
    Ok(())
}
