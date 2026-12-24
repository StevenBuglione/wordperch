use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder as _, ImageReader, Limits};
use wordperch_content::helper::{JobResult, Reply};
use wordperch_content::picture::{LARGE_WIDTH, LARGEST_FILE, SMALL_WIDTH};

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

fn write(picture: &DynamicImage, width: u32, output: &Path) -> Option<(u32, u32)> {
    let fitted;
    let shown = if picture.width() > width || picture.height() > width * 2 {
        fitted = picture.resize(width, width * 2, FilterType::CatmullRom);
        &fitted
    } else {
        picture
    };
    let drawn = crate::comic::on_white(shown);
    std::fs::write(output, crate::comic::encode(&drawn).ok()?).ok()?;
    Some(drawn.dimensions())
}

fn draw(from: &Path, small: &Path, large: &Path) -> Option<(u32, u32)> {
    let length = usize::try_from(std::fs::metadata(from).ok()?.len()).ok()?;
    if length > LARGEST_FILE {
        return None;
    }
    let picture = upright(std::fs::read(from).ok()?)?;
    write(&picture, SMALL_WIDTH, small)?;
    write(&picture, LARGE_WIDTH, large)
}

pub(crate) fn portrait(from: &Path, small: &Path, large: &Path) -> Reply {
    match draw(from, small, large) {
        Some((width, height)) => Reply::Done {
            result: JobResult::Portrait { width, height },
        },
        None => Reply::Failed {
            code: "invalid_picture".into(),
        },
    }
}
