use wordperch_plugin::audio_files;
use wordperch_plugin::folders::{self, FolderFailure, Opened};
use wordperch_plugin::music::{AudioInfo, Kind, MusicFailure, Picture, PictureType, Track};
use wordperch_plugin::records;

use crate::held::{self, Held, INSIDE, State, digest};
use crate::shelf::{find, missing};

const SONGS_ASKED: u32 = 3;
const LOOK_AGAIN_SECONDS: u32 = 60;

pub(crate) struct Playing {
    info: AudioInfo,
    file: Opened,
}

impl Track for Playing {
    fn info(&self) -> AudioInfo {
        self.info.clone()
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, MusicFailure> {
        Ok(self.file.read()?)
    }
}

pub(crate) fn open(track: &str, offset: u64) -> Result<Playing, MusicFailure> {
    if find(track)?.kind != Kind::Track {
        return Err(MusicFailure::CannotPlay);
    }
    let known = held::held(&[track.to_owned()]).remove(track);
    let known = known.filter(|held| held.state == State::Ready).ok_or_else(missing)?;
    let format = known.song().and_then(|song| song.format());
    let format = format.ok_or(MusicFailure::CannotPlay)?.into();
    let file = match folders::open(&known.folder, &known.path, &known.stamp, offset) {
        Err(FolderFailure::Changed) => return Err(MusicFailure::Busy(Some(LOOK_AGAIN_SECONDS))),
        opened => opened?,
    };
    let info = AudioInfo {
        format,
        length: file.size(),
        version: Some(digest(&known.stamp)),
    };
    Ok(Playing { info, file })
}

fn picture(song: &Held, size: u32) -> Option<Picture> {
    let cover = audio_files::cover(&song.folder, &song.path, &song.stamp, size);
    let bytes = cover.ok().flatten()?;
    let kind = if bytes.starts_with(b"\x89PNG") {
        PictureType::Png
    } else {
        PictureType::Jpeg
    };
    Some(Picture { type_: kind, bytes })
}

pub(crate) fn artwork(id: &str, size: u32) -> Result<Option<Picture>, MusicFailure> {
    let songs = if find(id)?.kind == Kind::Track {
        vec![id.to_owned()]
    } else {
        let inside = records::page(INSIDE, &format!("{id}/"), None, SONGS_ASKED);
        inside.into_iter().map(|entry| entry.value).collect()
    };
    let known = held::held(&songs);
    let mut known = songs.iter().filter_map(|id| known.get(id));
    Ok(known.find_map(|song| picture(song, size)))
}
