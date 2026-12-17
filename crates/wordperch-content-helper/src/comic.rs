//! The comic jobs: a CBR read with RARLAB's `UnRAR` the way junrar 7.5.5 reads it for the Kotlin server, and any
//! comic's page drawn as `Comic.render` draws it. `UnRAR` runs only here, under the helper's limits.
//!
//! junrar reads every header when it opens an archive, so the headers are listed first and damage anywhere in them
//! refuses the comic before any page is read. RAR 5, which junrar doesn't read, and encrypted headers or entries are
//! `unsupported_comic_archive`; an entry split over volumes or failing its CRC is `invalid_comic`.

use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits, Rgb, RgbImage};
use unrar::error::{Code, UnrarError};
use wordperch_content::comic::{
    self, Archive, ComicError, Kind, MAX_PAGE_BYTES, ReadEntry, Visit, page_bytes, read_archive,
};
use wordperch_content::helper::{JobResult, Reply};
use wordperch_content::pdf::DrawnPage;

/// The signature of a RAR 5 archive, which junrar refuses (`UnsupportedRarV5Exception`).
const RAR5: &[u8] = b"Rar!\x1a\x07\x01\x00";

const UNSUPPORTED: &str = "unsupported_comic_archive";

fn invalid(_: impl std::fmt::Debug) -> ComicError {
    ComicError::invalid()
}

/// A missing password is an encrypted archive; anything else a damaged one.
fn refused(error: &UnrarError) -> ComicError {
    match error.code {
        Code::MissingPassword | Code::BadPassword => ComicError::refused(UNSUPPORTED),
        _ => ComicError::invalid(),
    }
}

/// A RAR comic, read through `UnRAR`.
pub(crate) struct Rar<'p> {
    path: &'p Path,
}

impl<'p> Rar<'p> {
    /// Refuses what junrar refuses when it opens the archive: RAR 5, encrypted headers, damaged headers.
    pub(crate) fn open(path: &'p Path) -> Result<Self, ComicError> {
        let mut head = [0u8; 8];
        let read = std::fs::File::open(path)
            .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
            .map_err(invalid)?;
        if head[..read].starts_with(RAR5) {
            return Err(ComicError::refused(UNSUPPORTED));
        }
        let listing = unrar::Archive::new(path).open_for_listing().map_err(|e| refused(&e))?;
        if listing.has_encrypted_headers() {
            return Err(ComicError::refused(UNSUPPORTED));
        }
        for header in listing {
            header.map_err(|e| refused(&e))?;
        }
        Ok(Self { path })
    }
}

/// The name junrar gives an entry: its path with `/` between the parts.
fn entry_name(header: &unrar::FileHeader) -> String {
    header.filename.to_string_lossy().replace('\\', "/")
}

impl Archive for Rar<'_> {
    fn kind(&self) -> Kind {
        Kind::Rar
    }

    fn each(&mut self, _: &dyn Fn(&str) -> bool, visit: &mut Visit<'_>) -> Result<(), ComicError> {
        let mut cursor = unrar::Archive::new(self.path)
            .open_for_processing()
            .map_err(|e| refused(&e))?;
        while let Some(at) = cursor.read_header().map_err(|e| refused(&e))? {
            let header = at.entry();
            if header.is_directory() {
                cursor = at.skip().map_err(invalid)?;
                continue;
            }
            if header.is_encrypted() {
                return Err(ComicError::refused(UNSUPPORTED));
            }
            let (name, size, split) = (entry_name(header), header.unpacked_size, header.is_split());
            let (mut unread, mut rest) = (Some(at), None);
            let mut read = || {
                if size > MAX_PAGE_BYTES as u64 {
                    return Err(ComicError::refused("comic_page_limit"));
                }
                let at = unread.take().filter(|_| !split).ok_or_else(ComicError::invalid)?;
                let (bytes, next) = at.read().map_err(invalid)?;
                rest = Some(next);
                comic::bounded(bytes)
            };
            visit(&name, &mut read as &mut ReadEntry<'_>)?;
            cursor = match (rest, unread) {
                (Some(next), _) => next,
                (None, Some(at)) => at.skip().map_err(invalid)?,
                (None, None) => return Err(ComicError::invalid()),
            };
        }
        Ok(())
    }
}

fn reply(result: Result<JobResult, ComicError>) -> Reply {
    match result {
        Ok(result) => Reply::Done { result },
        Err(error) => Reply::Failed {
            code: error.code().to_owned(),
        },
    }
}

/// The `comic-read` job: a CBR's pages and ComicInfo.xml.
pub(crate) fn read(path: &Path, extract: Option<&Path>) -> Reply {
    reply(
        Rar::open(path)
            .and_then(|mut rar| read_archive(&mut rar, extract))
            .map(JobResult::Comic),
    )
}

/// The `comic-render` job: page `page` drawn at most `width` wide into `output` as a JPEG.
pub(crate) fn render(path: &Path, page: u32, width: u32, extracted: Option<&Path>, output: &Path) -> Reply {
    reply(draw_page(path, page, width, extracted, output).map(JobResult::ComicPage))
}

fn draw_page(
    path: &Path,
    page: u32,
    width: u32,
    extracted: Option<&Path>,
    output: &Path,
) -> Result<DrawnPage, ComicError> {
    let kind = comic::kind(path).ok_or_else(ComicError::invalid)?;
    let page = usize::try_from(page).map_err(invalid)?;
    let bytes = match kind {
        Kind::Rar => page_bytes(&mut Rar::open(path)?, page, extracted)?,
        kind => page_bytes(comic::open(path, kind)?.as_mut(), page, extracted)?,
    };
    let (w, h) = comic::size::dimensions(&bytes).ok_or_else(ComicError::invalid)?;
    let (target_w, target_h) = comic::drawn_size(w, h, width)?;
    let drawn = match decode(&bytes, w.cast_unsigned(), h.cast_unsigned()) {
        Some(picture) => scaled(picture, target_w, target_h),
        // What `ImageIO` decodes in part, or reads where these decoders don't, is drawn as a blank page.
        None => RgbImage::from_pixel(target_w, target_h, Rgb([255, 255, 255])),
    };
    let jpeg = encode(&drawn)?;
    std::fs::write(output, &jpeg).map_err(invalid)?;
    Ok(DrawnPage {
        width: drawn.width(),
        height: drawn.height(),
        bytes: jpeg.len() as u64,
    })
}

/// The picture on white at the size `ImageIO` reads for it (`w` × `h`), or `None` when it can't be decoded.
fn decode(bytes: &[u8], w: u32, h: u32) -> Option<RgbImage> {
    let picture = if let Some(picture) = wbmp(bytes) {
        DynamicImage::ImageLuma8(picture)
    } else {
        let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = Limits::default();
        limits.max_alloc = Some(1 << 30);
        reader.limits(limits);
        reader.decode().ok()?
    };
    let drawn = on_white(&picture);
    if drawn.dimensions() == (w, h) {
        return Some(drawn);
    }
    // A GIF decodes to its logical screen; `ImageIO`'s first image is its own size.
    let mut page = RgbImage::from_pixel(w, h, Rgb([255, 255, 255]));
    image::imageops::replace(&mut page, &drawn, 0, 0);
    Some(page)
}

/// A type 0 WBMP (`WBMPImageReader`), which the image crate doesn't read: one bit a pixel, 1 white, by rows.
fn wbmp(bytes: &[u8]) -> Option<image::GrayImage> {
    fn multi_byte(bytes: &[u8], at: &mut usize) -> Option<u32> {
        let mut value = 0u32;
        loop {
            let byte = *bytes.get(*at)?;
            *at += 1;
            value = value.checked_shl(7)? | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
    }
    if bytes.first() != Some(&0) || bytes.get(1).is_some_and(|b| b & 0x9F != 0) {
        return None;
    }
    let mut at = 2;
    let (w, h) = (multi_byte(bytes, &mut at)?, multi_byte(bytes, &mut at)?);
    if comic::size::dimensions(bytes) != Some((w.cast_signed(), h.cast_signed())) {
        return None;
    }
    let row = (w as usize).div_ceil(8);
    let data = bytes.get(at..at + row * h as usize)?;
    Some(image::GrayImage::from_fn(w, h, |x, y| {
        let byte = data[y as usize * row + x as usize / 8];
        image::Luma([if byte & (0x80 >> (x % 8)) != 0 { 255 } else { 0 }])
    }))
}

/// Scaled down in halves, then to size, each step bilinear (`Comic.scaled`).
fn scaled(mut image: RgbImage, width: u32, height: u32) -> RgbImage {
    let (mut w, mut h) = (image.width(), image.height());
    while w / 2 >= width && h / 2 >= height {
        w /= 2;
        h /= 2;
        image = image::imageops::resize(&image, w, h, FilterType::Triangle);
    }
    image::imageops::resize(&image, width, height, FilterType::Triangle)
}

/// The picture drawn over white, as onto a `TYPE_INT_RGB` page.
fn on_white(source: &DynamicImage) -> RgbImage {
    let rgba = source.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |c: u8| {
            let mixed = (u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        Rgb([over(r), over(g), over(b)])
    })
}

fn encode(image: &RgbImage) -> Result<Vec<u8>, ComicError> {
    use image::ImageEncoder as _;
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(invalid)?;
    Ok(out)
}
