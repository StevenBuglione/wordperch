use std::sync::Arc;

use wordperch_plugins_api::host::{
    Host as _, Plugged, PluginPlayer, PluginSpeaker, PluginVideo, VOICE_SERVICE, VoiceFormat,
};
use wordperch_plugins_api::registry::Registries as _;

use super::blocking;
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;

pub(in crate::api) async fn speakers<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<PluginSpeaker>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let (registries, reader) = (plugins.registries.clone(), reader.to_owned());
    let gate = blocking(move || registries.gate(false, Some(&reader))).await?;
    let mut speakers = plugins.host.speakers();
    speakers.retain(|speaker| gate.serves(&speaker.id));
    Ok(speakers)
}

pub(in crate::api) async fn music<S: Services>(
    api: &Arc<Api<S>>,
    reader: Option<&str>,
) -> Result<Vec<PluginPlayer>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let mut players = plugins.host.music(reader.unwrap_or_default());
    let (registries, reader) = (plugins.registries.clone(), reader.map(str::to_owned));
    let gate = blocking(move || registries.gate(reader.is_none(), reader.as_deref())).await?;
    players.retain(|player| gate.serves(&player.id));
    Ok(players)
}

pub(in crate::api) async fn video<S: Services>(
    api: &Arc<Api<S>>,
    reader: Option<&str>,
) -> Result<Vec<PluginVideo>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let mut found = plugins.host.video();
    let (registries, reader) = (plugins.registries.clone(), reader.map(str::to_owned));
    let gate = blocking(move || registries.gate(reader.is_none(), reader.as_deref())).await?;
    found.retain(|plugin| gate.serves(&plugin.id));
    Ok(found)
}

pub(in crate::api) async fn voices<S: Services>(api: &Arc<Api<S>>, reader: Option<&str>) -> Result<Vec<Plugged>, Stop> {
    let Some(plugins) = api.running_plugins().await else {
        return Ok(Vec::new());
    };
    let (registries, reader) = (plugins.registries.clone(), reader.map(str::to_owned));
    let gate = blocking(move || registries.gate(reader.is_none(), reader.as_deref())).await?;
    let mut voices = plugins.host.voices();
    voices.retain(|voice| gate.serves(&voice.plugin));
    Ok(voices)
}

pub(in crate::api) async fn voice_format<S: Services>(api: &Arc<Api<S>>) -> Option<VoiceFormat> {
    api.running_plugins().await?.host.voice_format(VOICE_SERVICE)
}
