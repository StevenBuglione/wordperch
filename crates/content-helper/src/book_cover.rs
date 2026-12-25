use std::path::Path;

use image::imageops::{FilterType, crop_imm, resize};
use image::{DynamicImage, RgbImage};
use wordperch_content::book_cover::{NARROWEST, SIDE, WIDEST};
use wordperch_content::helper::{JobResult, Reply};

use crate::picture::upright;

const ACROSS: u32 = 24;
const DOWN: u32 = 36;
const PLACES: u32 = 16;
const FARTHEST: f64 = 16.0;
const LEAST_ALIKE: f64 = 0.86;
const PLAIN: f64 = 9.0;
const LOOKED_AT: u32 = 288;

fn shape(picture: &RgbImage) -> f64 {
    f64::from(picture.width()) / f64::from(picture.height().max(1))
}

fn small(picture: &RgbImage) -> Vec<f64> {
    resize(picture, ACROSS, DOWN, FilterType::Triangle)
        .into_raw()
        .into_iter()
        .map(f64::from)
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    let count = u32::try_from(values.len()).unwrap_or(u32::MAX).max(1);
    values.iter().sum::<f64>() / f64::from(count)
}

fn alike(one: &[f64], other: &[f64]) -> bool {
    let apart: Vec<f64> = one.iter().zip(other).map(|(a, b)| (a - b).abs()).collect();
    if mean(&apart) > FARTHEST {
        return false;
    }
    let (middle, centre) = (mean(one), mean(other));
    let (mut both, mut first, mut second) = (0.0, 0.0, 0.0);
    for (a, b) in one.iter().zip(other) {
        let (a, b) = (a - middle, b - centre);
        both += a * b;
        first += a * a;
        second += b * b;
    }
    let spread = (first.max(second) / f64::from(ACROSS * DOWN * 3)).sqrt();
    spread < PLAIN || both >= LEAST_ALIKE * (first * second).sqrt()
}

fn window(whole: u32, share: f64) -> u32 {
    (1..=whole)
        .rev()
        .find(|part| f64::from(*part) <= f64::from(whole) * share + 0.5)
        .unwrap_or(1)
}

fn shows_the_same(file: &RgbImage, library: &RgbImage) -> bool {
    let wanted = small(library);
    if alike(&small(file), &wanted) {
        return true;
    }
    let (wide, tall) = file.dimensions();
    let kept = shape(library) / shape(file);
    let (width, height) = if kept < 1.0 {
        (window(wide, kept), tall)
    } else {
        (wide, window(tall, 1.0 / kept))
    };
    (0..=PLACES).any(|place| {
        let (x, y) = ((wide - width) * place / PLACES, (tall - height) * place / PLACES);
        alike(&small(&crop_imm(file, x, y, width, height).to_image()), &wanted)
    })
}

fn plausible(file: &DynamicImage, library: &DynamicImage) -> bool {
    let wide = f64::from(file.width()) / f64::from(file.height().max(1));
    file.width() >= library.width() && file.height() >= library.height() && (NARROWEST..=WIDEST).contains(&wide)
}

fn looked_at(picture: &DynamicImage) -> RgbImage {
    crate::comic::on_white(&picture.resize(LOOKED_AT, LOOKED_AT, FilterType::Triangle))
}

fn drawn(file: &Path, library: &Path, output: &Path) -> Option<()> {
    let library = upright(std::fs::read(library).ok()?)?;
    let file = upright(std::fs::read(file).ok()?)?;
    if !plausible(&file, &library) || !shows_the_same(&looked_at(&file), &looked_at(&library)) {
        return None;
    }
    let fitted = if file.width().max(file.height()) > SIDE {
        file.resize(SIDE, SIDE, FilterType::CatmullRom)
    } else {
        file
    };
    let bytes = crate::comic::encode(&crate::comic::on_white(&fitted)).ok()?;
    std::fs::write(output, bytes).ok()
}

pub(crate) fn whole(file: &Path, library: &Path, output: &Path) -> Reply {
    Reply::Done {
        result: JobResult::BookCover {
            whole: drawn(file, library, output).is_some(),
        },
    }
}
