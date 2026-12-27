use wordperch_core::permission::{Permission, Scope};

use crate::contract::{
    Body, Display, Location, Media, Method, Needs, Operation, Parameter, PathItem, Reply, Response, Schema, WebSocket,
};

mod admin;
mod admin_access;
mod agent_requests;
mod assistant;
mod audiobooks;
mod auth;
mod authors;
mod bookmarks;
mod books;
mod capabilities;
mod chapter_question;
mod devices;
mod diagnostics;
mod display;
mod editions;
mod genres;
mod helpers;
mod highlights;
mod home;
mod intelligence;
mod jobs;
mod loans;
mod me;
mod metadata;
mod music;
mod note_drafts;
mod note_pages;
mod note_way;
mod notebook;
mod notes;
mod pairings;
mod plugin_views;
mod plugins;
mod providers;
mod reader;
mod release;
mod screen;
mod search;
mod series;
mod setup;
mod showcase;
mod signed_in;
mod speech;
mod test_me;
mod video;
mod voice;

const PATHS: &[&[PathItem]] = &[
    setup::PATHS,
    me::account::PATHS,
    me::ai_tasks::PATHS,
    me::ai_threads::PATHS,
    me::ai_spaces::PATHS,
    me::ai_projects::PATHS,
    me::preferences::PATHS,
    me::shelves::PATHS,
    me::adding::PATHS,
    me::fitting::PATHS,
    me::fonts::PATHS,
    me::data::PATHS,
    me::lists::PATHS,
    me::providers::PATHS,
    me::connections::PATHS,
    me::automations::PATHS,
    me::integrations::PATHS,
    capabilities::PATHS,
    providers::PATHS,
    editions::sharing::PATHS,
    editions::study::PATHS,
    editions::progress::PATHS,
    editions::content::PATHS,
    metadata::PATHS,
    auth::PATHS,
    pairings::PATHS,
    agent_requests::PATHS,
    display::session::PATHS,
    display::browse::PATHS,
    display::bookmarks::PATHS,
    display::recaps::PATHS,
    display::note_pages::PATHS,
    display::speech::PATHS,
    display::study::PATHS,
    display::ai::PATHS,
    display::me::PATHS,
    display::music::PATHS,
    display::audiobooks::PATHS,
    display::xray::PATHS,
    display::lists::PATHS,
    display::book_actions::PATHS,
    display::progress::PATHS,
    display::chapters::PATHS,
    display::pages::PATHS,
    devices::PATHS,
    diagnostics::PATHS,
    signed_in::PATHS,
    admin_access::PATHS,
    reader::PATHS,
    books::catalog::PATHS,
    books::covers::PATHS,
    books::details::PATHS,
    books::intelligence::PATHS,
    books::xray::PATHS,
    test_me::PATHS,
    chapter_question::PATHS,
    helpers::PATHS,
    admin::setup::PATHS,
    admin::upkeep::PATHS,
    admin::address::PATHS,
    admin::updates::PATHS,
    admin::copies::PATHS,
    admin::overview::PATHS,
    admin::recipes::PATHS,
    admin::readers::PATHS,
    admin::folders::PATHS,
    admin::libraries::PATHS,
    admin::authors::PATHS,
    admin::sources::PATHS,
    admin::tidy::PATHS,
    admin::audiobooks::PATHS,
    admin::curation::PATHS,
    admin::plugins::PATHS,
    admin::plugin_folders::PATHS,
    admin::marketplace::PATHS,
    home::PATHS,
    authors::PATHS,
    genres::PATHS,
    series::PATHS,
    showcase::PATHS,
    speech::PATHS,
    music::PATHS,
    audiobooks::PATHS,
    screen::PATHS,
    video::PATHS,
    voice::PATHS,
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
    note_drafts::PATHS,
    note_pages::PATHS,
    note_way::PATHS,
    plugin_views::PATHS,
    plugins::PATHS,
];

#[must_use]
pub fn paths() -> Vec<&'static PathItem> {
    PATHS.iter().copied().flatten().collect()
}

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
