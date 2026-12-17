//! Every operation of the HTTP API, by area, in the contract's order.

use crate::contract::{
    Body, Display, Location, Media, Method, Operation, Parameter, PathItem, Reply, Response, Schema, WebSocket,
};

mod admin;
mod assistant;
mod auth;
mod authors;
mod bookmarks;
mod books;
mod capabilities;
mod devices;
mod display;
mod displays;
mod editions;
mod highlights;
mod home;
mod intelligence;
mod jobs;
mod loans;
mod me;
mod metadata;
mod note_drafts;
mod notebook;
mod notes;
mod pairings;
mod plugin_views;
mod plugins;
mod providers;
mod reader;
mod release;
mod search;
mod series;
mod setup;
mod showcase;

/// Every path of the API, area by area.
#[must_use]
pub fn paths() -> Vec<&'static PathItem> {
    [
        setup::PATHS,
        me::PATHS,
        capabilities::PATHS,
        providers::PATHS,
        editions::PATHS,
        metadata::PATHS,
        auth::PATHS,
        pairings::PATHS,
        display::PATHS,
        devices::PATHS,
        reader::PATHS,
        books::PATHS,
        admin::PATHS,
        home::PATHS,
        authors::PATHS,
        series::PATHS,
        showcase::PATHS,
        release::PATHS,
        jobs::PATHS,
        search::PATHS,
        loans::PATHS,
        bookmarks::PATHS,
        notes::PATHS,
        notebook::PATHS,
        highlights::PATHS,
        intelligence::PATHS,
        assistant::PATHS,
        displays::PATHS,
        note_drafts::PATHS,
        plugin_views::PATHS,
        plugins::PATHS,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Every WebSocket of the API.
#[must_use]
pub fn websockets() -> Vec<&'static WebSocket> {
    me::SOCKETS.iter().collect()
}

const fn error(status: &'static str) -> Response {
    Response {
        status,
        kind: Reply::Error,
    }
}

const fn reply(status: &'static str, description: &'static str, content: &'static [Media]) -> Response {
    Response {
        status,
        kind: Reply::Described { description, content },
    }
}
