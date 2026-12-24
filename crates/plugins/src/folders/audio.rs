use std::path::PathBuf;
use std::sync::Arc;

use wordperch_content::audio::{AudioFormat, CoverIn, MOST_FILES, Tags};
use wordperch_music_api::{LARGEST_SIZE, SMALLEST_SIZE};

use super::files;
use super::imports::{Told, away, or_told, still};
use crate::bindings::folders::wordperch::plugin::audio_files as wit;
use crate::bindings::folders::wordperch::plugin::folders::FolderFailure;
use crate::imports::State;

const fn format(format: AudioFormat) -> wit::FileFormat {
    match format {
        AudioFormat::Mp3 => wit::FileFormat::Mp3,
        AudioFormat::M4a => wit::FileFormat::M4a,
        AudioFormat::Flac => wit::FileFormat::Flac,
        AudioFormat::Wav => wit::FileFormat::Wav,
        AudioFormat::Ogg => wit::FileFormat::Ogg,
        AudioFormat::Opus => wit::FileFormat::Opus,
    }
}

fn shown(tags: Tags) -> wit::Tags {
    wit::Tags {
        format: format(tags.format),
        seconds: tags.seconds,
        title: tags.title,
        artist: tags.artist,
        album: tags.album,
        album_artist: tags.album_artist,
        disc: tags.disc,
        number: tags.number,
        year: tags.year,
        genre: tags.genre,
    }
}

impl wit::Host for State {
    async fn describe(&mut self, folder: String, paths: Vec<String>) -> Told<Vec<Option<wit::AudioFile>>> {
        let folder = or_told!(self.folder(&folder)?);
        if paths.len() > MOST_FILES {
            return Ok(Err(FolderFailure::Refused(format!(
                "At most {MOST_FILES} files are read at once."
            ))));
        }
        let reader = Arc::clone(&self.env.services.folders.reader);
        let read = away(move || {
            let found: Vec<_> = paths
                .iter()
                .map(|path| {
                    let file = files::open(&folder, path)?;
                    Some((files::stamp(&file)?, file))
                })
                .collect();
            let songs: Vec<PathBuf> = found.iter().flatten().map(|(_, file)| files::shared(file)).collect();
            let tags = if songs.is_empty() {
                Vec::new()
            } else {
                reader.tags(songs)?
            };
            let mut tags = tags.into_iter();
            let answers = found.into_iter().map(|one| {
                one.map(|(stamp, _)| wit::AudioFile {
                    stamp,
                    tags: tags.next().flatten().map(shown),
                })
            });
            Some(answers.collect())
        });
        Ok(read.await?.ok_or(FolderFailure::ReaderUnavailable))
    }

    async fn cover(&mut self, folder: String, path: String, stamp: String, size: u32) -> Told<Option<Vec<u8>>> {
        let folder = or_told!(self.folder(&folder)?);
        let shared = Arc::clone(&self.env.services.folders);
        let _turn = shared.drawing.acquire().await?;
        let reader = Arc::clone(&shared.reader);
        let size = size.clamp(SMALLEST_SIZE, LARGEST_SIZE);
        away(move || {
            let file = files::open(&folder, &path).ok_or(FolderFailure::NotFound)?;
            still(&file, &stamp)?;
            let inside = reader.cover(CoverIn::Song(files::shared(&file)), size);
            Ok(inside.or_else(|| {
                let beside = files::picture_beside(&folder, &path)?;
                reader.cover(CoverIn::Picture(files::shared(&beside)), size)
            }))
        })
        .await
    }
}
