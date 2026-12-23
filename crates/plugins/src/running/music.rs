use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::OwnedSemaphorePermit;
use wasmtime::Store;
use wasmtime::component::{Instance, ResourceAny};
use wordperch_contract::types::PluginData;
use wordperch_music_api::{
    Audio, Capabilities, Command, Destination, Details, Extra, Failure, Info, Item, LARGEST_PICTURE, LARGEST_SIZE,
    LONGEST_SEARCH, MOST_DESTINATIONS, MOST_ITEMS, Now, Page, Pending, Picture, PictureType, Plays, SMALLEST_SIZE,
    Source, View,
};
use wordperch_plugins_api::host::PluginPlayer;

use super::{Running, arm, classify, describe};
use crate::bindings::music::BackgroundMusicHost;
use crate::bindings::music::wordperch::plugin::music_types::MusicFailure;
use crate::bindings::music_artwork::MusicArtworkHost;
use crate::bindings::music_control::MusicControlHost;
use crate::bindings::music_destinations::MusicDestinationsHost;
use crate::bindings::music_metadata::MusicMetadataHost;
use crate::bindings::music_stream::MusicStreamHost;
use crate::imports::{Caller, State};
use crate::manifest::MusicSpec;

mod convert;

use convert::{capabilities, command, details, format, item, now, short, told, valid, view};

const ANSWER: Duration = Duration::from_secs(30);
const PART: Duration = Duration::from_secs(40);

#[derive(Debug, Clone)]
pub(crate) struct PlaysMusic {
    pub(crate) spec: MusicSpec,
    pub(crate) destination: String,
    pub(crate) data: Option<PluginData>,
}

struct Held {
    store: Store<State>,
    instance: Instance,
}

#[derive(Clone)]
pub struct PluginMusic {
    running: Arc<Running>,
    caller: Caller,
    can: Capabilities,
}

impl fmt::Debug for PluginMusic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginMusic")
            .field("plugin", &self.running)
            .field("can", &self.can)
            .finish_non_exhaustive()
    }
}

struct PluginAudio {
    held: Held,
    guest: MusicStreamHost,
    audio: ResourceAny,
    info: Info,
    running: Arc<Running>,
    ended: bool,
    _turn: OwnedSemaphorePermit,
}

impl fmt::Debug for PluginAudio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginAudio")
            .field("info", &self.info)
            .field("plugin", &self.running)
            .finish_non_exhaustive()
    }
}

async fn within<T>(
    limit: Duration,
    call: impl Future<Output = wasmtime::Result<Result<T, MusicFailure>>>,
) -> Result<T, Failure> {
    match tokio::time::timeout(limit, call).await {
        Ok(Ok(answer)) => answer.map_err(told),
        Ok(Err(error)) => Err(failed(&error)),
        Err(_) => Err(Failure::Unreachable),
    }
}

fn failed(error: &wasmtime::Error) -> Failure {
    Failure::Failed(describe(&classify(error)))
}

macro_rules! ask {
    ($held:expr, $world:ident, $interface:ident, $call:ident $(, $argument:expr)*) => {{
        let guest = $world::new(&mut $held.store, &$held.instance).map_err(|error| failed(&error))?;
        within(ANSWER, guest.$interface().$call(&mut $held.store $(, $argument)*)).await?
    }};
}

impl Running {
    pub fn music(self: &Arc<Self>, reader: &str) -> Option<PluginMusic> {
        let music = self.music.as_ref()?;
        (!self.closing()).then(|| PluginMusic {
            running: Arc::clone(self),
            caller: Caller::Reader(reader.to_owned()),
            can: capabilities(&music.spec),
        })
    }

    pub(crate) fn player(self: &Arc<Self>, reader: &str) -> Option<PluginPlayer> {
        let (source, music) = (self.music(reader)?, self.music.as_ref()?);
        Some(PluginPlayer {
            id: self.env.id.clone(),
            name: self.name.clone(),
            destination: music.destination.clone(),
            data: music.data.clone(),
            source: Arc::new(source),
        })
    }
}

impl PluginMusic {
    fn turn(&self) -> Result<OwnedSemaphorePermit, Failure> {
        Arc::clone(&self.running.listeners)
            .try_acquire_owned()
            .map_err(|_| Failure::Busy(None))
    }

    async fn hold(&self) -> Result<Held, Failure> {
        let running = &self.running;
        if running.closing() {
            return Err(Failure::Unreachable);
        }
        let mut store = super::new_store(&running.engine, &running.env, &self.caller, running.limits);
        let instance = tokio::time::timeout(super::CALL_TIMEOUT, async {
            let instance = running.pre.instance_pre().instantiate_async(&mut store).await?;
            let plugin = crate::bindings::WordperchPlugin::new(&mut store, &instance)?;
            let started = plugin.wordperch_plugin_plugin().call_start(&mut store).await?;
            Ok(started.map(|_| instance))
        })
        .await
        .map_err(|_| Failure::Unreachable)?
        .map_err(|error| failed(&error))?
        .map_err(|reason| Failure::Failed(short(&reason, 200)))?;
        arm(&mut store, ANSWER, running.limits.fuel);
        Ok(Held { store, instance })
    }

    fn has(declared: bool) -> Result<(), Failure> {
        declared.then_some(()).ok_or(Failure::NotSupported)
    }

    fn place(&self, destination: Option<&str>) -> Result<(), Failure> {
        match destination {
            Some(_) if !self.can.has(Extra::Destinations) => Err(Failure::NotSupported),
            None if self.can.has(Extra::Destinations) => Err(Failure::DestinationGone),
            Some(id) if !valid(id) => Err(Failure::DestinationGone),
            Some(_) | None => Ok(()),
        }
    }

    async fn begin(&self, track: &str, offset: u64) -> Result<Box<dyn Audio>, Failure> {
        let turn = self.turn()?;
        let mut held = self.hold().await?;
        let guest = MusicStreamHost::new(&mut held.store, &held.instance).map_err(|error| failed(&error))?;
        let stream = guest.wordperch_plugin_music_stream();
        let audio = within(ANSWER, stream.call_open(&mut held.store, track, offset)).await?;
        arm(&mut held.store, super::CALL_TIMEOUT, self.running.limits.fuel);
        let info = stream
            .audio()
            .call_info(&mut held.store, audio)
            .await
            .map_err(|error| failed(&error))?;
        Ok(Box::new(PluginAudio {
            info: Info {
                format: format(info.format),
                length: info.length,
                version: info.version.filter(|version| valid(version)),
            },
            held,
            guest,
            audio,
            running: Arc::clone(&self.running),
            ended: false,
            _turn: turn,
        }))
    }
}

impl Source for PluginMusic {
    fn capabilities(&self) -> Capabilities {
        self.can.clone()
    }

    fn browse<'a>(&'a self, asked: &'a View, cursor: Option<&'a str>, limit: u32) -> Pending<'a, Page> {
        Box::pin(async move {
            Self::has(self.can.offers(asked))?;
            let readable = match asked {
                View::Inside(id) => valid(id),
                View::Search(words) => !words.trim().is_empty() && words.chars().count() <= LONGEST_SEARCH,
                View::Albums | View::Playlists | View::Tracks => true,
            };
            if !readable || cursor.is_some_and(|cursor| !valid(cursor)) {
                return Err(Failure::NotFound);
            }
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let limit = limit.clamp(1, MOST_ITEMS);
            let asked = view(asked);
            let page = ask!(
                held,
                BackgroundMusicHost,
                wordperch_plugin_music,
                call_browse,
                &asked,
                cursor,
                limit
            );
            let most = usize::try_from(limit).unwrap_or(usize::MAX);
            Ok(Page {
                items: page.items.into_iter().take(most).filter_map(item).collect(),
                next: page.next.filter(|next| valid(next)),
            })
        })
    }

    fn find<'a>(&'a self, id: &'a str) -> Pending<'a, Item> {
        Box::pin(async move {
            if !valid(id) {
                return Err(Failure::NotFound);
            }
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let found = ask!(held, BackgroundMusicHost, wordperch_plugin_music, call_find, id);
            item(found).ok_or(Failure::NotFound)
        })
    }

    fn open<'a>(&'a self, track: &'a str, offset: u64) -> Pending<'a, Box<dyn Audio>> {
        Box::pin(async move {
            Self::has(self.can.streams())?;
            if !valid(track) {
                return Err(Failure::NotFound);
            }
            self.begin(track, offset).await
        })
    }

    fn artwork<'a>(&'a self, id: &'a str, size: u32) -> Pending<'a, Option<Picture>> {
        Box::pin(async move {
            Self::has(self.can.has(Extra::Artwork))?;
            if !valid(id) {
                return Err(Failure::NotFound);
            }
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let size = size.clamp(SMALLEST_SIZE, LARGEST_SIZE);
            let picture = ask!(
                held,
                MusicArtworkHost,
                wordperch_plugin_music_artwork,
                call_artwork,
                id,
                size
            );
            Ok(picture.and_then(|picture| {
                let kind = PictureType::of(&picture.bytes)?;
                (picture.bytes.len() <= LARGEST_PICTURE).then_some(Picture {
                    kind,
                    bytes: picture.bytes,
                })
            }))
        })
    }

    fn describe<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Details>> {
        Box::pin(async move {
            Self::has(self.can.has(Extra::Metadata))?;
            let most = usize::try_from(MOST_ITEMS).unwrap_or(usize::MAX);
            let asked: Vec<String> = ids.iter().filter(|id| valid(id)).take(most).cloned().collect();
            if asked.is_empty() {
                return Ok(Vec::new());
            }
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let found = ask!(
                held,
                MusicMetadataHost,
                wordperch_plugin_music_metadata,
                call_describe,
                &asked
            );
            Ok(details(found, &asked))
        })
    }

    fn control<'a>(&'a self, asked: &'a Command, destination: Option<&'a str>) -> Pending<'a, ()> {
        Box::pin(async move {
            Self::has(self.can.does(asked.needs()))?;
            self.place(destination)?;
            if matches!(asked, Command::Play(id) if !valid(id)) {
                return Err(Failure::NotFound);
            }
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let asked = command(asked);
            ask!(
                held,
                MusicControlHost,
                wordperch_plugin_music_control,
                call_control,
                &asked,
                destination
            );
            Ok(())
        })
    }

    fn now<'a>(&'a self, destination: Option<&'a str>) -> Pending<'a, Now> {
        Box::pin(async move {
            Self::has(self.can.plays.contains(&Plays::Controls))?;
            self.place(destination)?;
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let playing = ask!(
                held,
                MusicControlHost,
                wordperch_plugin_music_control,
                call_now,
                destination
            );
            Ok(now(playing, &self.can))
        })
    }

    fn destinations(&self) -> Pending<'_, Vec<Destination>> {
        Box::pin(async move {
            Self::has(self.can.has(Extra::Destinations))?;
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            let places = ask!(
                held,
                MusicDestinationsHost,
                wordperch_plugin_music_destinations,
                call_destinations
            );
            Ok(places
                .into_iter()
                .filter(|place| valid(&place.id) && !place.name.trim().is_empty())
                .take(MOST_DESTINATIONS)
                .map(|place| Destination {
                    name: short(place.name.trim(), 100),
                    id: place.id,
                    in_use: place.in_use,
                })
                .collect())
        })
    }

    fn choose<'a>(&'a self, destination: &'a str) -> Pending<'a, ()> {
        Box::pin(async move {
            Self::has(self.can.has(Extra::Destinations))?;
            self.place(Some(destination))?;
            let _turn = self.turn()?;
            let mut held = self.hold().await?;
            ask!(
                held,
                MusicDestinationsHost,
                wordperch_plugin_music_destinations,
                call_choose,
                destination
            );
            Ok(())
        })
    }
}

impl Audio for PluginAudio {
    fn info(&self) -> &Info {
        &self.info
    }

    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>> {
        Box::pin(async move {
            if self.ended {
                return Ok(None);
            }
            let mut stopping = self.running.stopping.subscribe();
            let part = tokio::select! {
                biased;
                _ = stopping.wait_for(|stop| *stop) => Err(Failure::Unreachable),
                part = self.part() => part,
            };
            self.ended = !matches!(part, Ok(Some(_)));
            part
        })
    }
}

impl PluginAudio {
    async fn part(&mut self) -> Result<Option<Vec<u8>>, Failure> {
        arm(&mut self.held.store, PART, self.running.limits.fuel);
        let audio = self.guest.wordperch_plugin_music_stream().audio();
        let deadline = Instant::now() + PART;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let part = within(left, audio.call_next(&mut self.held.store, self.audio)).await?;
            if part.as_ref().is_none_or(|bytes| !bytes.is_empty()) {
                return Ok(part);
            }
        }
    }
}
