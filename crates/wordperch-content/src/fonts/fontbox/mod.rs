//! Opening a font as `FontBox` 3.0.8 (`TTFParser`, or `OTFParser` for a CFF-flavoured font) does, which is the
//! Kotlin server's test of whether a font is readable. `FontBox` reads every table it knows when it opens a font,
//! and a font is refused when any of those reads throws, so each reader here follows `FontBox`'s reads and checks
//! exactly (including reading past a table into the next one, which `FontBox` allows up to the end of the file).
//! What `FontBox` then answers (glyph count, cmap, names) is kept for the Kotlin server's own checks.

mod cff;
pub(crate) mod cmap;
mod glyph;
mod gsub;
pub(crate) mod name;
pub(crate) mod stream;
mod tables;

use std::collections::HashMap;

use stream::{Fail, Read, Stream};

/// A table directory entry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entry {
    pub(crate) offset: u64,
    pub(crate) length: u64,
}

impl Entry {
    /// The table's bytes. The directory keeps only tables within the file.
    fn of(self, sfnt: &[u8]) -> &[u8] {
        let at = |n: u64| usize::try_from(n).unwrap_or(usize::MAX).min(sfnt.len());
        &sfnt[at(self.offset)..at(self.offset + self.length)]
    }
}

/// What a font that opened answers.
#[derive(Debug)]
pub(crate) struct Font<'a> {
    pub(crate) glyphs: u32,
    pub(crate) cmaps: Vec<cmap::Subtable<'a>>,
    pub(crate) names: name::Names<'a>,
    glyf: &'a [u8],
    loca: Vec<u64>,
}

impl<'a> Font<'a> {
    /// `getUnicodeCmapImpl(false)`: the first Unicode subtable in `FontBox`'s order of preference, else the first.
    pub(crate) fn unicode_cmap(&self) -> Option<&cmap::Subtable<'a>> {
        [(0, 4), (3, 10), (0, 3), (3, 1), (3, 0), (0, 1)]
            .iter()
            .find_map(|&(p, e)| self.cmaps.iter().find(|c| c.platform == p && c.encoding == e))
            .or_else(|| self.cmaps.first())
    }

    /// `getGlyph().getGlyph(0)` on a TrueType font.
    pub(crate) fn glyph_zero(&self) -> Read<()> {
        glyph::zero(self.glyf, &self.loca, self.glyphs)
    }
}

/// `TTFParser.parse` (`otf`: `OTFParser.parse`).
pub(crate) fn open(sfnt: &[u8], otf: bool) -> Read<Font<'_>> {
    let tables = directory(sfnt)?;
    let at = |tag: &[u8; 4]| {
        tables.get(tag).map(|&e| {
            let mut s = Stream::new(sfnt);
            // Every table's offset is within the file: the directory skipped the others.
            let _ = s.seek(i64::try_from(e.offset).unwrap_or(i64::MAX));
            (s, e)
        })
    };
    let maxp = at(b"maxp").map(|(mut s, _)| tables::maxp(&mut s)).transpose()?;
    let glyphs = maxp.unwrap_or(0);
    let loca_format = at(b"head").map(|(mut s, _)| tables::head(&mut s)).transpose()?;
    let h_metrics = at(b"hhea")
        .map(|(mut s, _)| tables::metrics_header(&mut s))
        .transpose()?;
    let v_metrics = at(b"vhea")
        .map(|(mut s, _)| tables::metrics_header(&mut s))
        .transpose()?;
    if let Some((mut s, e)) = at(b"hmtx") {
        tables::metrics(&mut s, h_metrics, glyphs, e.length)?;
    }
    if let Some((mut s, e)) = at(b"vmtx") {
        tables::metrics(&mut s, v_metrics, glyphs, e.length)?;
    }
    let loca = at(b"loca")
        .map(|(mut s, _)| tables::loca(&mut s, loca_format, glyphs))
        .transpose()?;
    let cmaps = at(b"cmap")
        .map(|(mut s, e)| cmap::read(&mut s, e.offset, glyphs))
        .transpose()?;
    let names = at(b"name").map(|(mut s, e)| name::read(&mut s, e)).transpose()?;
    if let Some((mut s, _)) = at(b"OS/2") {
        tables::os2(&mut s)?;
    }
    if let Some((mut s, _)) = at(b"post") {
        tables::post(&mut s, glyphs)?;
    }
    if let Some((mut s, _)) = at(b"kern") {
        tables::kern(&mut s)?;
    }
    if let Some((mut s, _)) = at(b"VORG") {
        tables::vorg(&mut s)?;
    }
    if let Some((mut s, _)) = at(b"GSUB") {
        gsub::read(&mut s)?;
    }
    if otf && let Some((_, e)) = at(b"CFF ") {
        cff::parse(e.of(sfnt))?;
    }
    mandatory(&tables, otf)?;
    let glyf = tables.get(b"glyf").map_or(&[][..], |e| e.of(sfnt));
    Ok(Font {
        glyphs,
        cmaps: cmaps.ok_or(Fail)?,
        names: names.ok_or(Fail)?,
        glyf,
        loca: loca.unwrap_or_default(),
    })
}

/// The table directory: a table with no length (but `glyf`) or one past the end of the file is left out, and a
/// tag listed twice keeps its last entry.
fn directory(sfnt: &[u8]) -> Read<HashMap<[u8; 4], Entry>> {
    let mut s = Stream::new(sfnt);
    s.fixed()?;
    let count = s.u16()?;
    s.u16s(3)?;
    let mut tables = HashMap::new();
    for _ in 0..count {
        let tag = s.bytes(4)?;
        let tag = [tag[0], tag[1], tag[2], tag[3]];
        s.u32()?;
        let entry = Entry {
            offset: u64::from(s.u32()?),
            length: u64::from(s.u32()?),
        };
        if (entry.length == 0 && &tag != b"glyf") || entry.offset + entry.length > sfnt.len() as u64 {
            continue;
        }
        tables.insert(tag, entry);
    }
    Ok(tables)
}

/// The tables `FontBox` requires: TrueType outlines need `loca` and `glyf`, and a TrueType font may not have CFF
/// outlines.
fn mandatory(tables: &HashMap<[u8; 4], Entry>, otf: bool) -> Read<()> {
    let has = |tag: &[u8; 4]| tables.contains_key(tag);
    if !(has(b"head") && has(b"hhea") && has(b"maxp") && has(b"post")) {
        return Err(Fail);
    }
    let postscript = otf || has(b"CFF ");
    let refused = if postscript {
        !otf
    } else {
        !(has(b"loca") && has(b"glyf"))
    };
    if refused {
        return Err(Fail);
    }
    if has(b"name") && has(b"hmtx") && has(b"cmap") {
        Ok(())
    } else {
        Err(Fail)
    }
}
