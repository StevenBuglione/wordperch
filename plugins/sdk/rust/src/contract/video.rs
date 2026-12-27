use std::collections::BTreeSet;

use super::{Checked, Finding};
use crate::Plugin;
use crate::draft::video::{
    FILE, Item, Kind, LONGEST_ID, LONGEST_SUMMARY, LONGEST_TITLE, Listed, MOST_ITEMS, MOST_LISTED, PicturePlace, Video,
    VideoArtwork, VideoDetails, VideoFailure, VideoFile, VideoSubtitles,
};
use crate::manifest::{VIDEO, VideoPart};
use crate::test_host::TestHost;

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(VIDEO, problem, fix))
}

fn listed<P: Plugin + Video + Default>(host: &TestHost<P>) -> Result<Vec<Listed>, Finding> {
    let (mut rows, mut after) = (Vec::new(), None);
    loop {
        let page = host.catalogue(after.as_deref()).or_else(|failure| {
            wrong(
                &format!("the catalogue failed on what the test host holds: {failure:?}"),
                "Return every item the source has, a page at a time.",
            )
        })?;
        if page.rows.len() > MOST_LISTED {
            return wrong(
                &format!("a page of the catalogue has {} rows", page.rows.len()),
                &format!("Return at most {MOST_LISTED} rows and `after` for the rest."),
            );
        }
        rows.extend(page.rows);
        if page.after.is_none() {
            break;
        }
        if page.after == after {
            return wrong("the catalogue never ends", "Return None for `after` on the last page.");
        }
        after = page.after;
    }
    let ids: BTreeSet<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    if ids.len() != rows.len() {
        return wrong(
            "the catalogue has the same id twice",
            "Give every item an id of its own.",
        );
    }
    if rows.is_empty() {
        return wrong(
            "the catalogue is empty, so nothing else can be checked",
            "Put at least one film with a file in the test host.",
        );
    }
    Ok(rows)
}

fn described<P: Plugin + Video + Default>(host: &TestHost<P>) -> Result<Vec<Item>, Finding> {
    let rows = listed(host)?;
    let mut items = Vec::new();
    for some in rows.chunks(MOST_ITEMS) {
        let ids: Vec<String> = some.iter().map(|row| row.id.clone()).collect();
        let found = host.items(&ids).or_else(|failure| {
            wrong(
                &format!("items() failed for ids the catalogue listed: {failure:?}"),
                "Return the items with these ids, and leave out one that is gone.",
            )
        })?;
        for row in some {
            let Some(item) = found.iter().find(|item| item.id == row.id) else {
                return wrong(
                    &format!("the catalogue lists '{}', and items() doesn't know it", row.id),
                    "List only what items() can describe.",
                );
            };
            if item.revision != row.revision {
                return wrong(
                    &format!("'{}' has one revision in the catalogue and another in items()", row.id),
                    "Give an item the same revision in both, and change it when the item changes.",
                );
            }
        }
        items.extend(found);
    }
    Ok(items)
}

pub fn the_manifest_declares_it<P: Plugin + Video + Default>(host: fn() -> TestHost<P>) -> Checked {
    let manifest = host().manifest();
    if manifest.provides.iter().any(|one| one.contract == VIDEO) && manifest.video.is_some() {
        return Ok(());
    }
    wrong(
        "plugin.json doesn't say the plugin has video, so WordPerch never asks it",
        r#"Add "provides": [{ "contract": "video", "version": 1 }] and "video": { "ways": ["FILE"] } to plugin.json."#,
    )
}

pub fn every_item_can_be_shown<P: Plugin + Video + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    let items = described(&host)?;
    let sections = host.sections().or_else(|failure| {
        wrong(
            &format!("sections() failed: {failure:?}"),
            "Return the folders or libraries the items are in.",
        )
    })?;
    for item in &items {
        if item.id.is_empty() || item.id.len() > LONGEST_ID {
            return wrong(
                &format!("'{}' has an id WordPerch drops", item.title),
                &format!("Give every item an id of 1 to {LONGEST_ID} characters that never changes."),
            );
        }
        if item.title.trim().is_empty() || item.title.chars().count() > LONGEST_TITLE {
            return wrong(
                &format!("'{}' has no title anyone could know it by", item.id),
                &format!("Give every item a title of 1 to {LONGEST_TITLE} characters. A file's name will do."),
            );
        }
        if let Some(section) = &item.section
            && !sections.iter().any(|one| one.id == *section)
        {
            return wrong(
                &format!("'{}' is in a section that sections() doesn't list", item.title),
                "List every section an item can be in, or nobody can be allowed to see it.",
            );
        }
        let owner = item.parent.as_ref();
        if let Some(parent) = owner.filter(|parent| !items.iter().any(|one| one.id == **parent)) {
            return wrong(
                &format!("'{}' belongs to '{parent}', which isn't in the catalogue", item.title),
                "List what a clip, season or episode belongs to as well.",
            );
        }
        if item.kind == Kind::Clip && (item.clip.is_none() || owner.is_none()) {
            return wrong(
                &format!("the clip '{}' doesn't say what it is or what it belongs to", item.title),
                "Give a clip its `clip` kind and its `parent`.",
            );
        }
    }
    Ok(())
}

pub fn a_restart_changes_no_id<P: Plugin + Video + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    let before = listed(&host)?;
    host.restart();
    if listed(&host)? == before {
        return Ok(());
    }
    wrong(
        "the catalogue has other ids or revisions after a restart",
        "Keep the ids in `records` or `storage`, or take them from the source.",
    )
}

pub fn an_unknown_item_is_left_out<P: Plugin + Video + Default>(host: fn() -> TestHost<P>) -> Checked {
    match host().items(&["nothing has this id".to_owned()]) {
        Ok(found) if found.is_empty() => Ok(()),
        told => wrong(
            &format!("asking for an unknown item gives {told:?}"),
            "Leave out an item that is gone. Don't fail for it.",
        ),
    }
}

pub fn every_file_can_be_opened<P: Plugin + Video + VideoFile + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    let mut files = 0;
    for item in described(&host)? {
        for version in item.versions.iter().filter(|version| version.way == FILE) {
            files += 1;
            let place = host.file(&item.id, &version.id).or_else(|failure| {
                wrong(
                    &format!("file() failed for '{}': {failure:?}", item.title),
                    "Return the folder, path and stamp the walk gave for this version.",
                )
            })?;
            if !host.holds(&place.folder, &place.path, &place.stamp) {
                return wrong(
                    &format!("file() names a file for '{}' that isn't in the folder", item.title),
                    "Return the folder, path and stamp exactly as the walk gave them.",
                );
            }
        }
    }
    if files == 0 {
        return wrong(
            "no item has a FILE version, so no file can be checked",
            "Put a film or trailer in the test host's folder.",
        );
    }
    Ok(())
}

pub fn a_file_that_is_gone_is_told<P: Plugin + Video + VideoFile + Default>(host: fn() -> TestHost<P>) -> Checked {
    match host().file("nothing has this id", "1") {
        Err(VideoFailure::NotFound) => Ok(()),
        told => wrong(
            &format!("asking for an unknown item's file gives {told:?}"),
            "Return VideoFailure::NotFound.",
        ),
    }
}

fn declares<P: Plugin + Default>(host: &TestHost<P>, part: VideoPart, name: &str) -> Checked {
    let manifest = host.manifest();
    if manifest.video.is_some_and(|video| video.tells(part)) {
        return Ok(());
    }
    wrong(
        &format!("plugin.json doesn't say the plugin has {name}, so WordPerch never asks for it"),
        &format!(r#"Add "has": ["{name}"] to "video" in plugin.json."#),
    )
}

fn all_ids<P: Plugin + Video + Default>(host: &TestHost<P>) -> Result<Vec<String>, Finding> {
    let mut ids: Vec<String> = listed(host)?.into_iter().map(|row| row.id).collect();
    ids.truncate(MOST_ITEMS - 1);
    ids.push("nothing has this id".to_owned());
    Ok(ids)
}

pub fn details_are_about_what_was_asked<P>(host: fn() -> TestHost<P>) -> Checked
where
    P: Plugin + Video + VideoDetails + Default,
{
    let host = host();
    declares(&host, VideoPart::Details, "DETAILS")?;
    let ids = all_ids(&host)?;
    let found = host.details(&ids).or_else(|failure| {
        wrong(
            &format!("details() failed for ids the catalogue listed: {failure:?}"),
            "Leave out an item nothing more is known about.",
        )
    })?;
    if found.is_empty() {
        return wrong(
            "nothing has any details, so they can't be checked",
            "Put a film with a summary or a genre in the test host.",
        );
    }
    for one in &found {
        if !ids.iter().rev().skip(1).any(|id| *id == one.id) {
            return wrong(
                &format!("details() tells about '{}', which nobody asked for", one.id),
                "Return only the ids that were asked for and that exist.",
            );
        }
        let long = one
            .summary
            .as_ref()
            .is_some_and(|text| text.chars().count() > LONGEST_SUMMARY);
        if long || one.summary.as_ref().is_some_and(|text| text.contains("</")) {
            return wrong(
                &format!("the summary of '{}' is too long or has markup in it", one.id),
                &format!("Return plain text of at most {LONGEST_SUMMARY} characters."),
            );
        }
    }
    Ok(())
}

pub fn every_picture_can_be_opened<P>(host: fn() -> TestHost<P>) -> Checked
where
    P: Plugin + Video + VideoArtwork + Default,
{
    let host = host();
    declares(&host, VideoPart::Artwork, "ARTWORK")?;
    let ids = all_ids(&host)?;
    let found = host.artwork(&ids).or_else(|failure| {
        wrong(
            &format!("artwork() failed for ids the catalogue listed: {failure:?}"),
            "Leave out an item without a picture.",
        )
    })?;
    if found.iter().all(|one| one.pictures.is_empty()) {
        return wrong(
            "nothing has a picture, so none can be checked",
            "Put a poster beside a film in the test host's folder.",
        );
    }
    for one in &found {
        for picture in &one.pictures {
            let PicturePlace::File(place) = &picture.place;
            if !host.holds(&place.folder, &place.path, &place.stamp) {
                return wrong(
                    &format!("artwork() names a picture for '{}' that isn't in the folder", one.id),
                    "Return the folder, path and stamp exactly as the walk gave them.",
                );
            }
        }
    }
    Ok(())
}

pub fn every_subtitle_file_can_be_opened<P>(host: fn() -> TestHost<P>) -> Checked
where
    P: Plugin + Video + VideoSubtitles + Default,
{
    let host = host();
    declares(&host, VideoPart::Subtitles, "SUBTITLES")?;
    let items = described(&host)?;
    let ids = all_ids(&host)?;
    let found = host.subtitles(&ids).or_else(|failure| {
        wrong(
            &format!("subtitles() failed for ids the catalogue listed: {failure:?}"),
            "Leave out an item without subtitles beside it.",
        )
    })?;
    if found.iter().all(|one| one.files.is_empty()) {
        return wrong(
            "nothing has subtitles beside it, so none can be checked",
            "Put an .srt file beside a film in the test host's folder.",
        );
    }
    for one in &found {
        let item = items.iter().find(|item| item.id == one.id);
        for file in &one.files {
            let made_for = |item: &Item| item.versions.iter().any(|version| version.id == file.version);
            if !item.is_some_and(made_for) {
                return wrong(
                    &format!(
                        "subtitles() names a version '{}' that '{}' doesn't have",
                        file.version, one.id
                    ),
                    "Return the id of one of the item's versions.",
                );
            }
            if !host.holds(&file.place.folder, &file.place.path, &file.place.stamp) {
                return wrong(
                    &format!("subtitles() names a file for '{}' that isn't in the folder", one.id),
                    "Return the folder, path and stamp exactly as the walk gave them.",
                );
            }
        }
    }
    Ok(())
}

#[macro_export]
macro_rules! video_contract {
    ($host:ident, file $(, $part:ident)*) => {
        $crate::__contract_tests! { video_contract, "video", $host, $crate::contract::video;
            the_manifest_declares_it,
            every_item_can_be_shown,
            a_restart_changes_no_id,
            an_unknown_item_is_left_out,
            every_file_can_be_opened,
            a_file_that_is_gone_is_told,
        }
        $($crate::__video_part_contract!($host, $part);)*
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __video_part_contract {
    ($host:ident, details) => {
        $crate::__contract_tests! { video_details_contract, "video", $host, $crate::contract::video;
            details_are_about_what_was_asked,
        }
    };
    ($host:ident, artwork) => {
        $crate::__contract_tests! { video_artwork_contract, "video", $host, $crate::contract::video;
            every_picture_can_be_opened,
        }
    };
    ($host:ident, subtitles) => {
        $crate::__contract_tests! { video_subtitles_contract, "video", $host, $crate::contract::video;
            every_subtitle_file_can_be_opened,
        }
    };
}
