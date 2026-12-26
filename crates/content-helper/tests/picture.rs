use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use wordperch_content::helper::{Helper, Limits};
use wordperch_content::picture::{Drawn, Sizes, fitted, media_type, portrait, sizes};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

fn drawn(bytes: &[u8]) -> Outcome<Option<Drawn>> {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default());
    Ok(portrait(&helper, bytes)?)
}

fn sized(bytes: &[u8]) -> Outcome<Option<Sizes>> {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default());
    Ok(sizes(&helper, bytes)?)
}

fn encoded(picture: &DynamicImage, format: ImageFormat) -> Outcome<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}

fn sides(bytes: &[u8]) -> Outcome<(u32, u32)> {
    let picture = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)?;
    Ok((picture.width(), picture.height()))
}

fn turned_on_its_side(jpeg: &[u8]) -> Vec<u8> {
    let exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let length = u16::try_from(exif.len() + 2).unwrap_or_default().to_be_bytes();
    let (start, rest) = jpeg.split_at(2);
    [start, &[0xFF, 0xE1], &length, exif, rest].concat()
}

#[test]
fn a_portrait_is_drawn_in_two_sizes_and_never_enlarged() -> Outcome<()> {
    let wide = DynamicImage::ImageRgb8(RgbImage::from_pixel(1600, 2000, Rgb([40, 80, 120])));
    let found = drawn(&encoded(&wide, ImageFormat::Png)?)?.ok_or("a portrait")?;
    assert_eq!((found.width, found.height), (1200, 1500));
    assert_eq!(sides(&found.large)?, (1200, 1500));
    assert_eq!(sides(&found.small)?, (240, 300));
    assert_eq!(found.version.len(), 32);
    let clear = DynamicImage::ImageRgba8(RgbaImage::from_pixel(100, 120, Rgba([0, 0, 0, 0])));
    let found = drawn(&encoded(&clear, ImageFormat::Png)?)?.ok_or("a small portrait")?;
    assert_eq!((sides(&found.small)?, sides(&found.large)?), ((100, 120), (100, 120)));
    let first = image::load_from_memory(&found.large)?.to_rgb8().get_pixel(50, 50).0;
    assert!(first.iter().all(|c| *c > 250), "clear parts are white: {first:?}");
    Ok(())
}

#[test]
fn a_photo_is_turned_upright_and_keeps_none_of_its_camera_data() -> Outcome<()> {
    let lying = DynamicImage::ImageRgb8(RgbImage::from_pixel(200, 100, Rgb([9, 9, 9])));
    let photo = turned_on_its_side(&encoded(&lying, ImageFormat::Jpeg)?);
    let found = drawn(&photo)?.ok_or("a portrait")?;
    assert_eq!((found.width, found.height), (100, 200));
    assert!(!found.large.windows(4).any(|part| part == b"Exif"));
    Ok(())
}

#[test]
fn what_is_not_a_usable_picture_is_no_portrait() -> Outcome<()> {
    let dot = DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, Rgb([1, 2, 3])));
    for bytes in [
        Vec::new(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
        encoded(&dot, ImageFormat::Png)?,
        encoded(&dot, ImageFormat::Png)?.into_iter().take(40).collect(),
    ] {
        assert_eq!(drawn(&bytes)?, None);
    }
    Ok(())
}

#[test]
fn a_cover_is_made_small_and_medium_and_never_enlarged_or_heavier() -> Outcome<()> {
    let byte = |n: u32| u8::try_from(n % 251).unwrap_or_default();
    let large = DynamicImage::ImageRgb8(RgbImage::from_fn(1000, 1500, |x, y| {
        Rgb([byte(x), byte(y), byte(x * y)])
    }));
    let source = encoded(&large, ImageFormat::Png)?;
    let found = sized(&source)?.ok_or("two sizes")?;
    assert_eq!((sides(&found.small)?, sides(&found.medium)?), ((240, 360), (540, 810)));
    assert!(found.small.len() < found.medium.len() && found.medium.len() < source.len());
    let plain = DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 455, Rgb([40, 80, 120])));
    let source = encoded(&plain, ImageFormat::Png)?;
    let found = sized(&source)?.ok_or("two sizes")?;
    assert_eq!(sides(&found.small)?, (240, 341));
    assert_eq!(found.medium, source, "a light picture that already fits stays as it is");
    assert_eq!(sized(b"no picture")?, None);
    Ok(())
}

fn fit(bytes: &[u8], width: u32) -> Outcome<Option<Vec<u8>>> {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default());
    Ok(fitted(&helper, bytes, width)?)
}

fn noisy(width: u32, height: u32) -> DynamicImage {
    let mut seed = 7_u32;
    DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [_, r, g, b] = seed.to_be_bytes();
        Rgb([r, g, b])
    }))
}

#[test]
fn a_picture_is_fitted_to_a_width_and_weighs_less() -> Outcome<()> {
    let source = encoded(&noisy(1500, 1000), ImageFormat::Png)?;
    let small = fit(&source, 480)?.ok_or("a fitted picture")?;
    assert_eq!(media_type(&small), Some("image/jpeg"));
    assert_eq!(sides(&small)?, (480, 320));
    let tall = encoded(&noisy(400, 2000), ImageFormat::Png)?;
    assert_eq!(sides(&fit(&tall, 480)?.ok_or("a tall picture")?)?, (192, 960));
    let same = fit(&source, 2160)?.ok_or("a picture that already fits")?;
    assert_eq!(sides(&same)?, (1500, 1000));
    assert!(same.len() < source.len());
    Ok(())
}

#[test]
fn a_picture_is_kept_as_it_is_when_drawing_it_again_would_not_help() -> Outcome<()> {
    let plain = DynamicImage::ImageRgb8(RgbImage::from_pixel(600, 400, Rgb([250, 250, 250])));
    let source = encoded(&plain, ImageFormat::Png)?;
    assert_eq!(fit(&source, 720)?.as_ref(), Some(&source));
    let light = encoded(&noisy(600, 400).blur(9.0), ImageFormat::Jpeg)?;
    let drawn = fit(&light, 480)?.ok_or("a fitted picture")?;
    assert!(drawn.len() <= light.len());
    Ok(())
}

#[test]
fn clear_parts_of_a_fitted_picture_stay_clear() -> Outcome<()> {
    let mut clear = noisy(1200, 600).to_rgba8();
    for (x, _, pixel) in clear.enumerate_pixels_mut() {
        pixel.0[3] = if x < 600 { 0 } else { u8::MAX };
    }
    let source = encoded(&DynamicImage::ImageRgba8(clear), ImageFormat::Png)?;
    let small = fit(&source, 480)?.ok_or("a fitted picture")?;
    assert_eq!(media_type(&small), Some("image/png"));
    let shown = image::load_from_memory(&small)?.to_rgba8();
    assert_eq!((shown.dimensions(), shown.get_pixel(5, 5).0[3]), ((480, 240), 0));
    let same = fit(&source, 1440)?.ok_or("a picture that fits")?;
    assert_eq!(media_type(&same), Some("image/png"));
    assert!(same.len() <= source.len());
    Ok(())
}

#[test]
fn what_cannot_be_fitted_is_left_to_the_book() -> Outcome<()> {
    let dot = DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, Rgb([1, 2, 3])));
    let moving = encoded(&noisy(900, 600), ImageFormat::Gif)?;
    for bytes in [
        Vec::new(),
        b"no picture".to_vec(),
        encoded(&dot, ImageFormat::Png)?,
        moving,
    ] {
        assert_eq!(fit(&bytes, 480)?, None);
    }
    Ok(())
}
