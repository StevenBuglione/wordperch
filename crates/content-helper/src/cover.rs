use std::path::Path;

use image::imageops::{FilterType, resize};
use wordperch_content::cover::{HEIGHT, WIDTH, check};
use wordperch_content::helper::{JobResult, Reply};

pub(crate) fn checked(path: &Path) -> Reply {
    let Some(picture) = crate::audio::whole(path).and_then(crate::audio::opened) else {
        return Reply::Failed {
            code: "invalid_cover".into(),
        };
    };
    let small = resize(&crate::comic::on_white(&picture), WIDTH, HEIGHT, FilterType::Triangle);
    let pixels: Vec<[u8; 3]> = small.pixels().map(|pixel| pixel.0).collect();
    Reply::Done {
        result: JobResult::Cover(check(&pixels)),
    }
}
