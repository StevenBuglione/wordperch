use super::{Checked, READER, everything, named, wrong};
use crate::Plugin;
use crate::music::{Artwork, LARGEST_PICTURE, Music};
use crate::test_host::{ServiceFault, TestHost};

const SIZE: u32 = 300;

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    named(&host(), "music-artwork", r#""ARTWORK" in "capabilities""#)
}

pub fn a_cover_is_a_small_picture<P: Plugin + Music + Artwork + Default>(host: fn() -> TestHost<P>) -> Checked {
    let mut pictures = 0;
    for item in everything(host)? {
        match host().listener(READER).artwork(&item.id, SIZE) {
            Ok(Some(picture)) if picture.bytes.is_empty() || picture.bytes.len() > LARGEST_PICTURE => {
                return wrong(
                    &format!("the cover of '{}' is empty or larger than 1 MiB", item.title),
                    "Ask your service for a picture near the size you are given.",
                );
            }
            Ok(Some(_)) => pictures += 1,
            Ok(None) => {}
            Err(failure) => {
                return wrong(
                    &format!(
                        "artwork() failed for '{}', which the plugin listed: {failure:?}",
                        item.title
                    ),
                    &format!("Return the picture, or None when it has none, and record it at size {SIZE}."),
                );
            }
        }
    }
    if pictures == 0 {
        return wrong(
            "the plugin declares ARTWORK, and nothing you recorded has a cover",
            "Record one cover, or leave ARTWORK out of plugin.json.",
        );
    }
    Ok(())
}

pub fn a_web_page_is_not_a_cover<P: Plugin + Music + Artwork + Default>(host: fn() -> TestHost<P>) -> Checked {
    if host().manifest().service.is_none() {
        return Ok(());
    }
    for item in everything(host)? {
        let page = ServiceFault::Status {
            status: 200,
            retry_after: None,
            body: "<html>Sign in</html>".to_owned(),
        };
        if matches!(
            host().with_service_fault(page).listener(READER).artwork(&item.id, SIZE),
            Ok(Some(_))
        ) {
            return wrong(
                "a web page was passed on as a cover",
                "Check the content type with PictureType::from_content_type before returning a Picture.",
            );
        }
    }
    Ok(())
}
