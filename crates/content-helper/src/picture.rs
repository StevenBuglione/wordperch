use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView as _, ImageDecoder as _, ImageFormat, ImageReader, Limits};
use wordperch_content::helper::{JobResult, Reply};
use wordperch_content::picture::{LARGE_WIDTH, LARGEST_DRAWING, LARGEST_FILE, MEDIUM_WIDTH, SMALL_WIDTH};

const LARGEST_SIDE: u32 = 16_384;
const SMALLEST_SIDE: u32 = 32;
const MOST_MEMORY: u64 = 256 << 20;

pub(crate) fn upright(bytes: Vec<u8>) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > LARGEST_SIDE || width.min(height) < SMALLEST_SIDE || decoder.total_bytes() > MOST_MEMORY {
        return None;
    }
    let turned = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(turned);
    Some(picture)
}

fn fits(picture: &DynamicImage, width: u32) -> bool {
    picture.width() <= width && picture.height() <= width * 2
}

fn encoded(picture: &DynamicImage, width: u32) -> Option<(Vec<u8>, (u32, u32))> {
    let fitted;
    let shown = if fits(picture, width) {
        picture
    } else {
        fitted = picture.resize(width, width * 2, FilterType::CatmullRom);
        &fitted
    };
    let drawn = crate::comic::on_white(shown);
    Some((crate::comic::encode(&drawn).ok()?, drawn.dimensions()))
}

fn write(picture: &DynamicImage, width: u32, output: &Path) -> Option<(u32, u32)> {
    let (bytes, sides) = encoded(picture, width)?;
    std::fs::write(output, bytes).ok()?;
    Some(sides)
}

fn write_smallest(source: &[u8], picture: &DynamicImage, width: u32, output: &Path) -> Option<(u32, u32)> {
    let (bytes, sides) = encoded(picture, width)?;
    let as_it_is = fits(picture, width) && source.len() <= bytes.len();
    std::fs::write(output, if as_it_is { source } else { &bytes }).ok()?;
    Some(sides)
}

fn taken(from: &Path, largest: usize) -> Option<Vec<u8>> {
    let length = usize::try_from(std::fs::metadata(from).ok()?.len()).ok()?;
    if length > largest {
        return None;
    }
    std::fs::read(from).ok()
}

fn draw(from: &Path, small: &Path, large: &Path) -> Option<(u32, u32)> {
    let picture = upright(taken(from, LARGEST_FILE)?)?;
    write(&picture, SMALL_WIDTH, small)?;
    write(&picture, LARGE_WIDTH, large)
}

fn draw_sizes(from: &Path, small: &Path, medium: &Path) -> Option<(u32, u32)> {
    let source = taken(from, LARGEST_FILE)?;
    let picture = upright(source.clone())?;
    write_smallest(&source, &picture, SMALL_WIDTH, small)?;
    write_smallest(&source, &picture, MEDIUM_WIDTH, medium)
}

fn see_through(picture: &DynamicImage) -> bool {
    picture.color().has_alpha() && picture.pixels().any(|(_, _, pixel)| pixel.0[3] < u8::MAX)
}

fn draw_fitted(from: &Path, width: u32, output: &Path) -> Option<(u32, u32)> {
    let source = taken(from, LARGEST_DRAWING)?;
    let picture = upright(source.clone())?;
    let (bytes, sides) = if see_through(&picture) {
        let fitted = if fits(&picture, width) {
            picture.clone()
        } else {
            picture.resize(width, width * 2, FilterType::CatmullRom)
        };
        let mut bytes = std::io::Cursor::new(Vec::new());
        fitted.write_to(&mut bytes, ImageFormat::Png).ok()?;
        (bytes.into_inner(), fitted.dimensions())
    } else {
        encoded(&picture, width)?
    };
    if source.len() <= bytes.len() {
        std::fs::write(output, source).ok()?;
        return Some(picture.dimensions());
    }
    std::fs::write(output, bytes).ok()?;
    Some(sides)
}

pub(crate) fn fit(from: &Path, width: u32, output: &Path) -> Reply {
    drawn(draw_fitted(from, width, output))
}

pub(crate) fn portrait(from: &Path, small: &Path, large: &Path) -> Reply {
    drawn(draw(from, small, large))
}

pub(crate) fn cover_sizes(from: &Path, small: &Path, medium: &Path) -> Reply {
    drawn(draw_sizes(from, small, medium))
}

fn drawn(sides: Option<(u32, u32)>) -> Reply {
    match sides {
        Some((width, height)) => Reply::Done {
            result: JobResult::Portrait { width, height },
        },
        None => Reply::Failed {
            code: "invalid_picture".into(),
        },
    }
}
