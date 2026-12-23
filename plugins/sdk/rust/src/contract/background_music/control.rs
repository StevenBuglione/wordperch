use super::{Checked, Finding, READER, declared, first, named, shown, wrong};
use crate::Plugin;
use crate::manifest::MusicControl;
use crate::music::{Command, Control, Music, RepeatMode};
use crate::test_host::TestHost;

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    named(&host(), "music-control", r#""CONTROLS" in "plays""#)
}

pub fn every_declared_control_works<P: Plugin + Music + Control + Default>(host: fn() -> TestHost<P>) -> Checked {
    let item = first(host)?;
    for control in declared(&host())?.controls {
        let commands = match control {
            MusicControl::Play => vec![Command::Play(item.id.clone()), Command::Resume],
            MusicControl::Pause => vec![Command::Pause],
            MusicControl::Next => vec![Command::Next],
            MusicControl::Previous => vec![Command::Previous],
            MusicControl::Seek => vec![Command::Seek(0), Command::Seek(30)],
            MusicControl::Volume => vec![Command::Volume(0), Command::Volume(100)],
            MusicControl::Repeat => [RepeatMode::All, RepeatMode::One, RepeatMode::Off]
                .map(Command::Repeat)
                .to_vec(),
            MusicControl::Shuffle => vec![Command::Shuffle(true), Command::Shuffle(false)],
            MusicControl::Unknown => Vec::new(),
        };
        for command in commands {
            let host = host();
            let place = place(&host)?;
            if let Err(failure) = host.listener(READER).control(command.clone(), place.as_deref()) {
                return wrong(
                    &format!("control({command:?}) failed on the answers you recorded: {failure:?}"),
                    "Do everything the manifest's music.controls names, or take it out of the list.",
                );
            }
        }
    }
    Ok(())
}

fn place<P: Plugin + Default>(host: &TestHost<P>) -> Result<Option<String>, Finding> {
    let names = declared(host)?.interfaces().contains(&"music-destinations");
    Ok(names.then(|| host.destination()))
}

pub fn what_is_playing_is_told<P: Plugin + Music + Control + Default>(host: fn() -> TestHost<P>) -> Checked {
    let host = host();
    let place = place(&host)?;
    let now = host.listener(READER).now(place.as_deref()).or_else(|failure| {
        wrong(
            &format!("now() failed on the answers you recorded: {failure:?}"),
            "Record what your service answers when asked what is playing.",
        )
    })?;
    if now.volume.is_some_and(|volume| volume > 100) {
        return wrong("the volume is over 100", "Return the volume from 0 to 100.");
    }
    now.item
        .iter()
        .chain(&now.track)
        .try_for_each(|item| shown(std::slice::from_ref(item)))
}
