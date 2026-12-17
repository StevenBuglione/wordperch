//! The standard 14 fonts' metrics as `PDFBox` reads them from its AFM files, for a font a PDF names but does not
//! embed. pdfium draws such a font with a substitute whose ascent and descent differ, so the two numbers `PDFBox`'s
//! stripper depends on come from here instead: the glyph height (`LegacyPDFStreamEngine.computeFontHeight`, half
//! the font's bounding box, or its cap height when that is smaller) and the width of a space (`getSpaceWidth`).

/// A standard font's metrics, in thousandths of the font size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standard {
    pub height: f32,
    pub space: f32,
}

/// `(name, bounding box bottom, top, cap height, space width)` from the Adobe AFM files.
const FONTS: &[(&str, f32, f32, f32, f32)] = &[
    ("Courier", -250.0, 805.0, 562.0, 600.0),
    ("Courier-Bold", -250.0, 801.0, 562.0, 600.0),
    ("Courier-Oblique", -250.0, 805.0, 562.0, 600.0),
    ("Courier-BoldOblique", -250.0, 801.0, 562.0, 600.0),
    ("Helvetica", -225.0, 931.0, 718.0, 278.0),
    ("Helvetica-Bold", -228.0, 962.0, 718.0, 278.0),
    ("Helvetica-Oblique", -225.0, 931.0, 718.0, 278.0),
    ("Helvetica-BoldOblique", -228.0, 962.0, 718.0, 278.0),
    ("Times-Roman", -218.0, 898.0, 662.0, 250.0),
    ("Times-Bold", -218.0, 935.0, 676.0, 250.0),
    ("Times-Italic", -217.0, 883.0, 653.0, 250.0),
    ("Times-BoldItalic", -218.0, 921.0, 669.0, 250.0),
    ("Symbol", -293.0, 1010.0, 0.0, 250.0),
    ("ZapfDingbats", -143.0, 820.0, 0.0, 278.0),
];

/// The other names `PDFBox` maps to a standard font (`Standard14Fonts`).
const ALIASES: &[(&str, &str)] = &[
    ("Arial", "Helvetica"),
    ("Arial,Bold", "Helvetica-Bold"),
    ("Arial,Italic", "Helvetica-Oblique"),
    ("Arial,BoldItalic", "Helvetica-BoldOblique"),
    ("CourierNew", "Courier"),
    ("CourierNew,Bold", "Courier-Bold"),
    ("CourierNew,Italic", "Courier-Oblique"),
    ("CourierNew,BoldItalic", "Courier-BoldOblique"),
    ("CourierCourierNew", "Courier"),
    ("Times", "Times-Roman"),
    ("TimesNewRoman", "Times-Roman"),
    ("TimesNewRoman,Bold", "Times-Bold"),
    ("TimesNewRoman,Italic", "Times-Italic"),
    ("TimesNewRoman,BoldItalic", "Times-BoldItalic"),
    ("Symbol,Bold", "Symbol"),
    ("Symbol,Italic", "Symbol"),
    ("Symbol,BoldItalic", "Symbol"),
];

/// The metrics of the standard font `name` names, if it names one.
pub fn standard(name: &str) -> Option<Standard> {
    let name = ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, to)| *to);
    let &(_, bottom, top, cap, space) = FONTS.iter().find(|(font, ..)| *font == name)?;
    let half = (top - bottom) / 2.0;
    let height = if cap != 0.0 && cap < half { cap } else { half };
    Some(Standard { height, space })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helvetica_is_half_its_box_and_aliases_resolve() {
        assert_eq!(
            standard("Helvetica"),
            Some(Standard {
                height: 578.0,
                space: 278.0
            })
        );
        assert_eq!(standard("Arial,Bold").map(|s| s.height), Some(595.0));
        assert_eq!(standard("Times-Roman").map(|s| s.height), Some(558.0));
        assert_eq!(standard("Garamond"), None);
    }
}
