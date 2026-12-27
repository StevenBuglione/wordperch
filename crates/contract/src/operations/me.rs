use super::{Needs, Permission, Schema, WebSocket};
use crate::types as t;

pub(super) mod account;
pub(super) mod adding;
pub(super) mod ai_projects;
pub(super) mod ai_spaces;
pub(super) mod ai_tasks;
pub(super) mod ai_threads;
pub(super) mod automations;
pub(super) mod connections;
pub(super) mod data;
pub(super) mod fitting;
pub(super) mod fonts;
pub(super) mod integrations;
pub(super) mod lists;
pub(super) mod preferences;
pub(super) mod providers;
pub(super) mod shelves;

pub(super) const SOCKETS: &[WebSocket] = &[WebSocket {
    path: "/api/v2/me/voice/live",
    id: "voiceLive",
    needs: Needs::Permission(Permission::UseAi),
    summary: "One reader's live talk with the voice they chose. The device opens with the book and its place, then sends listen before each spoken question or text for a typed one; the server answers with connected, then heard and answer, and closes after denied or ended. Nothing is recorded.",
    origin: "The Origin header must be one of the server's configured origins; any other closes the socket with 1008 (untrusted_origin) before anything is read or sent. The reader's session cookie signs it in; without one, or when the reader may not talk, the server sends denied and closes with 1008.",
    client: Schema::of::<t::VoiceClientMessage>(),
    server: Schema::of::<t::VoiceServerMessage>(),
    binary: "24 kHz 16-bit mono PCM, both ways: the reader's speech, passed on only inside a listening window, and the voice's speech while replies are spoken.",
}];

const NOT_ACCEPTABLE: &str = "The request accepts no JSON";
