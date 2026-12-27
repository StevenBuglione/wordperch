use wordperch_video_api::{
    ClipKind, Description, Drawn, Failure, FilePlace, Identifier, Item, Kind, LONGEST_ID, LONGEST_SUMMARY,
    LONGEST_TITLE, Listed, Listing, MOST_BESIDE, MOST_GENRES, Picture, PictureKind, Section, Subtitled, Subtitles,
    Version,
};

use crate::bindings::video::exports::wordperch::draft::video;
use crate::bindings::video::wordperch::draft::video_types as types;
use crate::bindings::video_artwork::exports::wordperch::draft::video_artwork as artwork;
use crate::bindings::video_details::exports::wordperch::draft::video_details as details;
use crate::bindings::video_subtitles::exports::wordperch::draft::video_subtitles as subtitles;

const FILE: &str = "FILE";
const LONGEST_PATH: usize = 2048;
const LONGEST_VALUE: usize = 100;
const LONGEST_LANGUAGE: usize = 35;
const MOST_SECTIONS: usize = 200;
const MOST_IDENTIFIERS: usize = 20;
const MOST_VERSIONS: usize = 20;

pub(super) fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn line(text: &str) -> Option<String> {
    let line = short(text.trim(), LONGEST_TITLE);
    (!line.is_empty()).then_some(line)
}

pub(super) fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID && !id.chars().any(char::is_control)
}

pub(super) fn told(failure: types::VideoFailure) -> Failure {
    match failure {
        types::VideoFailure::NotSignedIn => Failure::NotSignedIn,
        types::VideoFailure::NotFound => Failure::NotFound,
        types::VideoFailure::NotAllowed => Failure::NotAllowed,
        types::VideoFailure::CannotPlay(reason) => Failure::CannotPlay(short(&reason, 200)),
        types::VideoFailure::Busy(seconds) => Failure::Busy(seconds),
        types::VideoFailure::Unreachable => Failure::Unreachable,
        types::VideoFailure::Failed(reason) => Failure::Failed(short(&reason, 200)),
    }
}

const fn kind(kind: types::Kind) -> Kind {
    match kind {
        types::Kind::Film => Kind::Film,
        types::Kind::Series => Kind::Series,
        types::Kind::Season => Kind::Season,
        types::Kind::Episode => Kind::Episode,
        types::Kind::Collection => Kind::Collection,
        types::Kind::Clip => Kind::Clip,
    }
}

const fn clip(kind: types::ClipKind) -> ClipKind {
    match kind {
        types::ClipKind::Trailer => ClipKind::Trailer,
        types::ClipKind::Teaser => ClipKind::Teaser,
        types::ClipKind::Featurette => ClipKind::Featurette,
        types::ClipKind::Interview => ClipKind::Interview,
        types::ClipKind::BehindTheScenes => ClipKind::BehindTheScenes,
        types::ClipKind::DeletedScene => ClipKind::DeletedScene,
        types::ClipKind::Other => ClipKind::Other,
    }
}

pub(super) fn sections(found: Vec<types::Section>) -> Vec<Section> {
    let named = |one: types::Section| {
        let name = line(&one.name)?;
        valid(&one.id).then_some(Section { id: one.id, name })
    };
    found.into_iter().take(MOST_SECTIONS).filter_map(named).collect()
}

pub(super) fn listing(found: video::Listing) -> Result<Listing, Failure> {
    let usable = |one: &video::Listed| valid(&one.id) && one.revision.len() <= LONGEST_ID;
    if !found.rows.iter().all(usable) || found.after.as_ref().is_some_and(|after| !valid(after)) {
        return Err(Failure::Failed("it listed something without a usable id".to_owned()));
    }
    let rows = found.rows.into_iter().map(|one| Listed {
        id: one.id,
        revision: one.revision,
    });
    Ok(Listing {
        rows: rows.collect(),
        after: found.after,
    })
}

fn identifier(one: types::Identifier) -> Option<Identifier> {
    let usable = |text: &str| !text.is_empty() && text.len() <= LONGEST_VALUE && !text.chars().any(char::is_control);
    (usable(&one.kind) && usable(&one.value)).then_some(Identifier {
        kind: one.kind,
        value: one.value,
    })
}

pub(super) fn item(found: types::Item) -> Option<Item> {
    let versions = found.versions.into_iter().filter(|one| valid(&one.id));
    let identifiers = found.identifiers.into_iter().take(MOST_IDENTIFIERS);
    Some(Item {
        title: line(&found.title)?,
        id: found.id,
        revision: found.revision,
        kind: kind(found.kind),
        parent: found.parent.filter(|parent| valid(parent)),
        number: found.number,
        clip: found.clip.map(clip),
        year: found.year.filter(|year| (1800..=9999).contains(year)),
        section: found.section.filter(|section| valid(section)),
        identifiers: identifiers.filter_map(identifier).collect(),
        minimum_age: found.minimum_age.filter(|age| *age < 100),
        versions: versions
            .take(MOST_VERSIONS)
            .map(|one| Version {
                file: one.way == FILE,
                id: one.id,
            })
            .collect(),
    })
}

pub(super) fn place(found: types::FilePlace) -> Option<FilePlace> {
    let usable = valid(&found.folder) && found.path.len() <= LONGEST_PATH && found.stamp.len() <= LONGEST_ID;
    usable.then_some(FilePlace {
        folder: found.folder,
        path: found.path,
        stamp: found.stamp,
    })
}

fn paragraphs(text: &str) -> Option<String> {
    let kept = text.chars().filter(|letter| *letter == '\n' || !letter.is_control());
    let kept: String = kept.take(LONGEST_SUMMARY).collect();
    let kept = kept.trim();
    (!kept.is_empty()).then(|| kept.to_owned())
}

pub(super) fn description(found: details::Description) -> Description {
    let mut genres = Vec::new();
    for genre in found
        .genres
        .iter()
        .filter_map(|genre| line(&short(genre, LONGEST_VALUE)))
    {
        if genres.len() < MOST_GENRES && !genres.contains(&genre) {
            genres.push(genre);
        }
    }
    Description {
        id: found.id,
        summary: found.summary.as_deref().and_then(paragraphs),
        genres,
    }
}

const fn picture_kind(kind: artwork::PictureKind) -> PictureKind {
    match kind {
        artwork::PictureKind::Poster => PictureKind::Poster,
        artwork::PictureKind::Backdrop => PictureKind::Backdrop,
        artwork::PictureKind::Still => PictureKind::Still,
    }
}

pub(super) fn drawn(found: artwork::Drawn) -> Drawn {
    let mut pictures: Vec<Picture> = Vec::new();
    for one in found.pictures {
        let artwork::PicturePlace::File(named) = one.place;
        let kind = picture_kind(one.kind);
        if let Some(place) = place(named)
            && pictures.iter().all(|other| other.kind != kind)
        {
            pictures.push(Picture { kind, place });
        }
    }
    Drawn { id: found.id, pictures }
}

fn language(tag: &str) -> bool {
    let letters = |part: &str| (1..=8).contains(&part.len()) && part.bytes().all(|one| one.is_ascii_alphanumeric());
    tag.len() <= LONGEST_LANGUAGE && tag.split('-').all(letters)
}

pub(super) fn subtitled(found: subtitles::Subtitled) -> Subtitled {
    let usable = |one: subtitles::Spoken| {
        valid(&one.version).then_some(())?;
        Some(Subtitles {
            place: place(one.place).filter(|place| Subtitles::readable(&place.path))?,
            version: one.version,
            language: one.language.filter(|tag| language(tag)),
            name: one.name.as_deref().and_then(line),
            forced: one.forced,
            sounds: one.sounds,
        })
    };
    let files = found.files.into_iter().filter_map(usable);
    Subtitled {
        files: files.take(MOST_BESIDE).collect(),
        id: found.id,
    }
}
