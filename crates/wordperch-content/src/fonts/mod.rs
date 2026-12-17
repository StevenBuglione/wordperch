//! Reader fonts, checked and normalised as the Kotlin server's `FontFiles` does: every upload becomes one plain
//! OpenType file (TTF or CFF-flavoured OTF). WOFF is inflated and WOFF2 decoded (with its transformed `glyf`,
//! `loca` and `hmtx` rebuilt) to the same bytes, and the result must open as Apache `FontBox` 3.0.8 opens it, which
//! [`fontbox`] reproduces. Anything malformed, too large or not a single font is refused with the same code.
//!
//! Where this can't match the JDK exactly, the difference is confined to fonts built to break a parser:
//! - A composite glyph 0 whose parts refer back to it, nested deeper than the JVM's stack, overflows it in `FontBox`
//!   (refused); here its parts aren't followed, as `FontBox` ignores every other error in them (accepted).
//! - Bytes after a WOFF2's Brotli stream are refused by the JDK's decoder only when it has read to the end of its
//!   input; on large streams that depends on where it refills its window (see `woff2::tail_noticed`).

mod fontbox;
mod glyf;
mod reader;
mod sfnt;
mod woff;
mod woff2;

use wordperch_domain::kotlin;

/// The largest file a reader may upload.
pub const MAX_UPLOAD: usize = 10 * 1024 * 1024;
/// The largest font a WOFF or WOFF2 may expand into, so a small file can't unpack into a huge one.
pub const MAX_SFNT: u64 = 48 * 1024 * 1024;

/// Why a file was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("font_unreadable")]
    Unreadable,
    #[error("font_collection")]
    Collection,
    #[error("font_too_large")]
    TooLarge,
}

impl Refusal {
    /// The API failure code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unreadable => "font_unreadable",
            Self::Collection => "font_collection",
            Self::TooLarge => "font_too_large",
        }
    }
}

/// A font ready to keep: its plain OpenType bytes and what its tables say. `family` and `style` are as the JVM
/// writes them out (half a surrogate pair cut by the length limit becomes `?`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub sfnt: Vec<u8>,
    pub family: String,
    pub style: String,
    pub format: &'static str,
    pub glyphs: u32,
    pub variable: bool,
    pub scripts: Vec<&'static str>,
    pub weight: u32,
    pub italic: bool,
}

/// `FontFiles.check`.
pub fn check(upload: &[u8]) -> Result<Checked, Refusal> {
    if upload.len() > MAX_UPLOAD {
        return Err(Refusal::TooLarge);
    }
    if upload.len() < 12 {
        return Err(Refusal::Unreadable);
    }
    let (format, sfnt) = match &upload[..4] {
        b"wOFF" => ("woff", woff::decode(upload)?),
        b"wOF2" => ("woff2", woff2::decode(upload)?),
        b"ttcf" => return Err(Refusal::Collection),
        b"OTTO" => ("otf", upload.to_vec()),
        b"true" | b"\0\x01\0\0" => ("ttf", upload.to_vec()),
        _ => return Err(Refusal::Unreadable),
    };
    parse(sfnt, format)
}

/// The characters a font must have for each writing system it is listed with, in the order they're listed.
const PROBES: [(&str, &str); 8] = [
    ("Latin", "AaZz"),
    ("Cyrillic", "\u{416}\u{436}"),
    ("Greek", "\u{3A9}\u{3C9}"),
    ("Han", "\u{6587}\u{6F22}"),
    ("Kana", "\u{304B}\u{30AB}"),
    ("Hangul", "\u{D55C}"),
    ("Arabic", "\u{639}"),
    ("Hebrew", "\u{5E9}"),
];

fn parse(sfnt: Vec<u8>, format: &'static str) -> Result<Checked, Refusal> {
    let tables = sfnt::tables(&sfnt)?;
    let has = |tag: &[u8; 4]| tables.contains_key(tag);
    if [b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name"]
        .iter()
        .any(|t| !has(t))
        || !(has(b"glyf") || has(b"CFF ") || has(b"CFF2"))
    {
        return Err(Refusal::Unreadable);
    }
    let cff = &sfnt[..4] == b"OTTO";
    let font = fontbox::open(&sfnt, cff).map_err(|_| Refusal::Unreadable)?;
    if font.glyphs < 1 {
        return Err(Refusal::Unreadable);
    }
    let cmap = font.unicode_cmap().ok_or(Refusal::Unreadable)?;
    let names = &font.names;
    let family = names.get(16, 3, 1, 0x409).or_else(|| names.english(1));
    let family = family
        .map(|f| kotlin::take(kotlin::trim(&f), 80).into_owned())
        .filter(|f| !f.is_empty());
    let family = family.ok_or(Refusal::Unreadable)?;
    let style = names.get(17, 3, 1, 0x409).or_else(|| names.english(2));
    let style = style
        .map(|s| kotlin::take(kotlin::trim(&s), 40).into_owned())
        .filter(|s| !s.is_empty());
    if !cff {
        font.glyph_zero().map_err(|_| Refusal::Unreadable)?;
    }
    let scripts = PROBES
        .iter()
        .filter(|(_, probe)| probe.chars().all(|c| cmap.glyph(c as i32) > 0))
        .map(|&(script, _)| script)
        .collect();
    let (weight, italic) = weight_and_slant(&sfnt, &tables);
    Ok(Checked {
        family,
        style: style.unwrap_or_else(|| "Regular".to_owned()),
        format,
        glyphs: font.glyphs,
        variable: has(b"fvar"),
        scripts,
        weight,
        italic,
        sfnt,
    })
}

/// Weight and slant from `OS/2` (when it's long enough), else `head`'s `macStyle`.
fn weight_and_slant(sfnt: &[u8], tables: &std::collections::HashMap<[u8; 4], sfnt::Span>) -> (u32, bool) {
    let u16_at = |at: usize| u32::from(u16::from_be_bytes([sfnt[at], sfnt[at + 1]]));
    let os2 = tables.get(b"OS/2").filter(|t| t.len() >= 64).map(|t| t.start);
    let mac_style = tables
        .get(b"head")
        .filter(|t| t.len() >= 46)
        .map_or(0, |t| u16_at(t.start + 44));
    let weight = os2
        .map(|at| u16_at(at + 4))
        .filter(|w| (1..=1000).contains(w))
        .unwrap_or(if mac_style & 1 != 0 { 700 } else { 400 });
    let italic = os2.map_or(mac_style & 2 != 0, |at| u16_at(at + 62) & 1 != 0);
    (weight, italic)
}
