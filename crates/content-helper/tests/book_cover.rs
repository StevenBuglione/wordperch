use std::io::Cursor;
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use wordperch_content::book_cover::{SIDE, from_picture};
use wordperch_content::helper::{Helper, Limits};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

const LIBRARY: (u32, u32) = (320, 455);

fn whole(file: &[u8], library: &[u8]) -> Outcome<Option<Vec<u8>>> {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default());
    Ok(from_picture(&helper, file, library)?)
}

fn encoded(picture: &DynamicImage) -> Outcome<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

fn covers() -> Outcome<Vec<(String, DynamicImage)>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/flutter/assets/welcome");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "jpg") {
            found.push((path.display().to_string(), image::open(&path)?));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

fn shaped(picture: &DynamicImage, width: u32, height: u32) -> DynamicImage {
    picture.resize_exact(width, height, FilterType::Triangle)
}

fn squeezed(picture: &DynamicImage) -> DynamicImage {
    shaped(picture, LIBRARY.0, LIBRARY.1)
}

fn cut(picture: &DynamicImage, place: u32) -> DynamicImage {
    let (wide, tall) = LIBRARY;
    let filled = if picture.width() * tall < picture.height() * wide {
        shaped(picture, wide, picture.height() * wide / picture.width())
    } else {
        shaped(picture, picture.width() * tall / picture.height(), tall)
    };
    let (left, top) = (filled.width() - wide, filled.height() - tall);
    filled.crop_imm(left * place / 100, top * place / 100, wide, tall)
}

fn sides(bytes: &[u8]) -> Outcome<(u32, u32)> {
    let picture = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)?;
    Ok((picture.width(), picture.height()))
}

#[test]
fn a_cover_the_library_squeezed_or_cut_is_found_whole_in_the_file() -> Outcome<()> {
    let covers = covers()?;
    assert!(covers.len() > 10);
    for (name, cover) in &covers {
        for (width, height) in [(330, 600), (372, 600), (480, 600), (600, 600)] {
            let file = shaped(cover, width, height);
            let bytes = encoded(&file)?;
            for library in [squeezed(&file), cut(&file, 0), cut(&file, 41)] {
                let found = whole(&bytes, &encoded(&library)?)?;
                let found = found.ok_or_else(|| format!("{name} at {width} x {height}"))?;
                assert_eq!(sides(&found)?.1, SIDE.min(height), "{name}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_cover_somebody_chose_in_the_library_stays() -> Outcome<()> {
    let covers = covers()?;
    for (at, (name, file)) in covers.iter().enumerate() {
        let bytes = encoded(&shaped(file, 640, 1000))?;
        for (other, (chosen, cover)) in covers.iter().enumerate() {
            if at != other {
                let library = encoded(&squeezed(cover))?;
                assert_eq!(whole(&bytes, &library)?, None, "{name} in place of {chosen}");
            }
        }
    }
    Ok(())
}

#[test]
fn another_colour_or_a_plain_page_is_another_cover() -> Outcome<()> {
    let (_, cover) = covers()?.remove(0);
    let file = encoded(&shaped(&cover, 640, 1000))?;
    let mut other = squeezed(&cover);
    other.invert();
    assert_eq!(whole(&file, &encoded(&other)?)?, None);
    let page = DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 455, Rgb([250, 250, 250])));
    assert_eq!(whole(&file, &encoded(&page)?)?, None);
    Ok(())
}

#[test]
fn a_smaller_or_oddly_shaped_picture_is_not_used() -> Outcome<()> {
    let (_, cover) = covers()?.remove(0);
    for (width, height) in [(319, 480), (330, 454), (480, 1000), (1010, 1000)] {
        let file = shaped(&cover, width, height);
        let library = encoded(&squeezed(&file))?;
        assert_eq!(whole(&encoded(&file)?, &library)?, None, "{width} x {height}");
    }
    let library = encoded(&squeezed(&cover))?;
    assert_eq!(whole(b"no picture", &library)?, None);
    assert_eq!(whole(&encoded(&cover)?, b"no picture")?, None);
    Ok(())
}

#[test]
fn a_large_picture_is_made_small_enough_for_a_list() -> Outcome<()> {
    for (name, cover) in covers()? {
        let file = shaped(&cover, 1600, 2560);
        let found = whole(&encoded(&file)?, &encoded(&squeezed(&file))?)?.ok_or("a cover")?;
        assert_eq!(sides(&found)?, (600, 960), "{name}");
        assert!(found.len() < 300_000, "{name}: {} bytes", found.len());
    }
    Ok(())
}
