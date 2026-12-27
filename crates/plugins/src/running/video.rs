use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use wasmtime::Store;
use wasmtime::component::Instance;
use wordperch_plugins_api::host::PluginVideo;
use wordperch_video_api::{
    Description, Drawn, Failure, FilePlace, Item, Listing, MOST_ITEMS, MOST_LISTED, Opened, Pending, Section, Source,
    Subtitled,
};

use super::{Running, arm, classify, describe};
use crate::bindings::video::VideoHost;
use crate::bindings::video::wordperch::draft::video_types::VideoFailure;
use crate::bindings::video_artwork::VideoArtworkHost;
use crate::bindings::video_details::VideoDetailsHost;
use crate::bindings::video_file::VideoFileHost;
use crate::bindings::video_subtitles::VideoSubtitlesHost;
use crate::folders::{directory, files};
use crate::imports::{Caller, State};
use crate::manifest::VideoPart;

mod convert;

use convert::{description, drawn, item, listing, place, sections, short, subtitled, told, valid};

const ANSWER: Duration = Duration::from_secs(30);

struct Held {
    store: Store<State>,
    instance: Instance,
}

#[derive(Clone)]
struct PluginFilms(Arc<Running>);

impl fmt::Debug for PluginFilms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PluginFilms").field(&self.0).finish()
    }
}

async fn within<T>(call: impl Future<Output = wasmtime::Result<Result<T, VideoFailure>>>) -> Result<T, Failure> {
    match tokio::time::timeout(ANSWER, call).await {
        Ok(Ok(answer)) => answer.map_err(told),
        Ok(Err(error)) => Err(failed(&error)),
        Err(_) => Err(Failure::Unreachable),
    }
}

fn failed(error: &wasmtime::Error) -> Failure {
    Failure::Failed(describe(&classify(error)))
}

macro_rules! ask {
    ($films:expr, $world:ident, $interface:ident, $call:ident $(, $argument:expr)*) => {{
        let mut held = $films.hold().await?;
        let guest = $world::new(&mut held.store, &held.instance).map_err(|error| failed(&error))?;
        within(guest.$interface().$call(&mut held.store $(, $argument)*)).await?
    }};
}

impl Running {
    pub(crate) fn video(self: &Arc<Self>) -> Option<PluginVideo> {
        self.video.as_ref()?;
        (!self.closing()).then(|| PluginVideo {
            id: self.env.id.clone(),
            name: self.name.clone(),
            source: Arc::new(PluginFilms(Arc::clone(self))),
        })
    }
}

impl PluginFilms {
    fn asked<'a>(&self, part: VideoPart, ids: &'a [String]) -> &'a [String] {
        let tells = self.0.video.as_ref().is_some_and(|video| video.tells(part));
        let most = if tells { MOST_ITEMS } else { 0 };
        ids.get(..most).unwrap_or(ids)
    }

    async fn hold(&self) -> Result<Held, Failure> {
        let running = &self.0;
        if running.closing() {
            return Err(Failure::Unreachable);
        }
        let mut store = super::new_store(&running.engine, &running.env, &Caller::Plugin, running.limits);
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
}

impl Source for PluginFilms {
    fn sections(&self) -> Pending<'_, Vec<Section>> {
        Box::pin(async move {
            let found = ask!(self, VideoHost, wordperch_draft_video, call_sections);
            Ok(sections(found))
        })
    }

    fn catalogue<'a>(&'a self, after: Option<&'a str>) -> Pending<'a, Listing> {
        Box::pin(async move {
            let found = ask!(self, VideoHost, wordperch_draft_video, call_catalogue, after);
            if found.rows.len() > MOST_LISTED {
                return Err(Failure::Failed(format!("it listed more than {MOST_LISTED} at once")));
            }
            listing(found)
        })
    }

    fn items<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Item>> {
        Box::pin(async move {
            let asked = ids.get(..MOST_ITEMS).unwrap_or(ids);
            if asked.is_empty() {
                return Ok(Vec::new());
            }
            let found = ask!(self, VideoHost, wordperch_draft_video, call_items, asked);
            let wanted = found.into_iter().filter(|one| asked.contains(&one.id));
            Ok(wanted.take(MOST_ITEMS).filter_map(item).collect())
        })
    }

    fn file<'a>(&'a self, item: &'a str, version: &'a str) -> Pending<'a, FilePlace> {
        Box::pin(async move {
            if !valid(item) || !valid(version) {
                return Err(Failure::NotFound);
            }
            let found = ask!(
                self,
                VideoFileHost,
                wordperch_draft_video_file,
                call_file,
                item,
                version
            );
            place(found).ok_or(Failure::NotFound)
        })
    }

    fn details<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Description>> {
        Box::pin(async move {
            let asked = self.asked(VideoPart::Details, ids);
            if asked.is_empty() {
                return Ok(Vec::new());
            }
            let found = ask!(
                self,
                VideoDetailsHost,
                wordperch_draft_video_details,
                call_details,
                asked
            );
            let wanted = found.into_iter().filter(|one| asked.contains(&one.id));
            Ok(wanted.take(MOST_ITEMS).map(description).collect())
        })
    }

    fn artwork<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Drawn>> {
        Box::pin(async move {
            let asked = self.asked(VideoPart::Artwork, ids);
            if asked.is_empty() {
                return Ok(Vec::new());
            }
            let found = ask!(
                self,
                VideoArtworkHost,
                wordperch_draft_video_artwork,
                call_artwork,
                asked
            );
            let wanted = found.into_iter().filter(|one| asked.contains(&one.id));
            Ok(wanted.take(MOST_ITEMS).map(drawn).collect())
        })
    }

    fn subtitles<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Subtitled>> {
        Box::pin(async move {
            let asked = self.asked(VideoPart::Subtitles, ids);
            if asked.is_empty() {
                return Ok(Vec::new());
            }
            let found = ask!(
                self,
                VideoSubtitlesHost,
                wordperch_draft_video_subtitles,
                call_subtitles,
                asked
            );
            let wanted = found.into_iter().filter(|one| asked.contains(&one.id));
            Ok(wanted.take(MOST_ITEMS).map(subtitled).collect())
        })
    }

    fn open(&self, place: &FilePlace) -> Result<Opened, Failure> {
        let (env, asked) = (&self.0.env, &place.folder);
        let chosen = env
            .services
            .store
            .read(|db| directory(db, &env.id, asked).map_err(wordperch_store::StoreError::Sqlite));
        let chosen = chosen.map_err(|error| Failure::Failed(error.to_string()))?;
        let folder = chosen.and_then(|chosen| env.services.folders.folder(&chosen));
        let folder = folder.ok_or(Failure::NotFound)?;
        let file = files::open(&folder, &place.path).ok_or(Failure::NotFound)?;
        if files::stamp(&file).as_ref() != Some(&place.stamp) {
            return Err(Failure::NotFound);
        }
        let size = file.metadata().map_err(|_| Failure::NotFound)?.len();
        Ok(Opened { file, size })
    }
}
