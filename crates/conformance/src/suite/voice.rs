use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use wordperch_testkit::voice::checks::{WORDS, speech};
use wordperch_testkit::voice::{KEY, VoiceServer};

use super::annotations::{pair_tv, signed_out};
use super::plugins::owner;
use super::{Context, Scenario, refused, text};
use crate::client::{As, Client, Frame, Reply, Talk};
use crate::json::Lookup as _;

const AVAILABILITY: &str = "/api/v2/me/voice";
const LIVE: &str = "/api/v2/me/voice/live";
const AGENTS: &str = "/api/v2/me/voice/agents";
const AGENT: &str = "/api/v2/me/voice/agents/server";
const DONE: &str = "/api/v2/me/voice/actions";
const SERVICE: &str = "/api/v2/admin/voice";
const SAMPLE: &str = "/api/v2/me/voice/agents/server/sample";
const FIRST: &str = "/api/v2/admin/voice/first";
const OWNERS_ONLY: &str = "/api/v2/admin/voice/owner/elsewhere";
const TEST: &str = "/api/v2/admin/voice/test";
const NONE: &str = "No voice is set up on this server. The owner can add one in Admin, AI and X-Ray.";
const PREFERENCES: &str = "/api/v2/me/preferences";
const OFF: &str = "You turned Talk off. Turn it on in Settings, Voice and chats.";
const SIGN_IN: &str = "Sign in to WordPerch, then try Talk again.";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader is told whether they may talk",
            run: availability,
        },
        Scenario {
            name: "the voice socket refuses a session it can't open",
            run: refusals,
        },
        Scenario {
            name: "a live voice service is the owner's to connect",
            run: ownership,
        },
        Scenario {
            name: "a reader talks with the owner's voice after agreeing to where it goes",
            run: talking,
        },
    ]
}

fn availability(cx: &Context<'_>) -> anyhow::Result<()> {
    let reply = cx.client.get(cx.reader(), AVAILABILITY)?.expect(200)?;
    ensure!(
        *reply.json()? == json!({"available": false, "account": "", "reason": NONE, "code": "codex_voice_unavailable"}),
        "no voice on this server: {:?}",
        reply.body
    );
    signed_out(cx, &Method::GET, AVAILABILITY, None)?;
    let tv = tv(cx)?;
    cx.client.get(As::Cookie(&tv), AVAILABILITY)?.expect(401)?;
    cx.client
        .get(As::Bearer(&format!("wpk_{}", "A".repeat(43))), AVAILABILITY)?
        .expect(401)?;
    Ok(())
}

fn tv(cx: &Context<'_>) -> anyhow::Result<String> {
    if cx.state.get("voice-tv").is_none() {
        pair_tv(cx, cx.reader(), "voice-tv", "voice-tv-id")?;
    }
    cx.state.get("voice-tv").context("no TV paired")
}

fn denied(reply: &Reply, code: &str, reason: &str) -> anyhow::Result<()> {
    let frames = reply.json()?.at("frames");
    ensure!(
        *frames.at(0) == json!({"type": "denied", "code": code, "reason": reason}) && frames.at(1).at("close") == 1008,
        "refused with {code}: {frames}"
    );
    Ok(())
}

fn closed(reply: &Reply, code: u64, reason: &str) -> anyhow::Result<()> {
    let first: &Value = reply.json()?.at("frames").at(0);
    ensure!(
        first.at("close") == code && first.at("reason") == reason,
        "closed {code}: {:?}",
        reply.body
    );
    Ok(())
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let open = [Frame::Text(
        r#"{"type":"open","bookId":"b1","href":"c1.xhtml","offset":0}"#.into(),
    )];
    let foreign = cx.client.websocket(
        cx.reader(),
        LIVE,
        Some("https://elsewhere.example"),
        Talk {
            send: &[],
            frames: 4,
            seconds: 10,
        },
    )?;
    closed(&foreign, 1008, "untrusted_origin")?;
    let bare = cx.client.websocket(
        cx.reader(),
        LIVE,
        Some(""),
        Talk {
            send: &open,
            frames: 4,
            seconds: 10,
        },
    )?;
    closed(&bare, 1008, "untrusted_origin")?;
    let forged = format!("wordperch-reader={}", "A".repeat(43));
    let tv = tv(cx)?;
    let none = cx.client.websocket(cx.reader(), LIVE, None, asking(&open))?;
    denied(&none, "codex_voice_unavailable", NONE)?;
    for (n, who) in [As::Nobody, As::Cookie(&forged), As::Cookie(&tv)]
        .into_iter()
        .enumerate()
    {
        let reply = cx.client.websocket(
            who,
            LIVE,
            None,
            Talk {
                send: &open,
                frames: 4,
                seconds: 10,
            },
        )?;
        denied(&reply, "sign_in_required", SIGN_IN).with_context(|| format!("session {n}"))?;
    }
    cx.client
        .websocket(
            As::Bearer(&format!("wpk_{}", "A".repeat(43))),
            LIVE,
            None,
            Talk {
                send: &[],
                frames: 4,
                seconds: 20,
            },
        )?
        .expect(401)?;
    Ok(())
}

const fn asking(send: &[Frame]) -> Talk<'_> {
    Talk {
        send,
        frames: 4,
        seconds: 10,
    }
}

fn ownership(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let owner = As::Cookie(&owner);
    let service = json!({"address": "ws://127.0.0.1:9", "key": "synthetic"});
    for who in [As::Nobody, cx.reader()] {
        ensure!(cx.client.get(who, SERVICE)?.status >= 401, "read by a reader");
        ensure!(cx.client.put(who, SERVICE, &service)?.status >= 401, "set by a reader");
        ensure!(cx.client.delete(who, SERVICE)?.status >= 401, "removed by a reader");
        ensure!(
            cx.client.put(who, FIRST, &json!({}))?.status >= 401,
            "chosen by a reader"
        );
        ensure!(
            cx.client.post(who, TEST, &json!({}))?.status >= 401,
            "tried by a reader"
        );
        ensure!(
            cx.client.put(who, OWNERS_ONLY, &json!({"on": true}))?.status >= 401,
            "turned on by a reader"
        );
    }
    let none = cx.client.get(owner, SERVICE)?.expect(200)?;
    ensure!(
        none.json()?.at("address") == "" && *none.json()?.at("agents") == json!([]),
        "{}",
        none.json()?
    );
    let put = |body: Value| cx.client.put(owner, SERVICE, &body);
    refused(
        &put(json!({"address": "file:///etc/passwd"}))?,
        422,
        "voice_address_refused",
    )?;
    refused(
        &put(json!({"address": "ws://93.184.216.34"}))?,
        422,
        "voice_address_refused",
    )?;
    refused(&put(service)?, 503, "voice_unavailable")?;
    refused(
        &put(json!({"adress": "ws://127.0.0.1:9"}))?,
        400,
        "invalid_voice_service",
    )?;
    refused(
        &cx.client.put(owner, FIRST, &json!({"agent": "server"}))?,
        404,
        "voice_agent_not_found",
    )?;
    refused(&cx.client.post(owner, TEST, &json!({}))?, 404, "voice_agent_not_found")?;
    refused(
        &cx.client.put(owner, OWNERS_ONLY, &json!({"on": true, "agreed": "1"}))?,
        409,
        "voice_reader_required",
    )?;
    let off = cx.client.put(owner, OWNERS_ONLY, &json!({"on": false}))?;
    ensure!(
        off.expect(200)?.json()?.get("ownerVoices").is_none(),
        "a voice nobody added"
    );
    let agents = cx.client.get(cx.reader(), AGENTS)?.expect(200)?;
    ensure!(*agents.json()? == json!({"agents": []}), "{}", agents.json()?);
    ensure!(cx.client.get(As::Nobody, AGENTS)?.status == 401, "listed for nobody");
    refused(
        &cx.client.put(
            cx.reader(),
            AGENT,
            &json!({"allowed": true, "destination": "elsewhere"}),
        )?,
        404,
        "voice_agent_not_found",
    )
}

struct Booth<'a> {
    cx: &'a Context<'a>,
    client: Client,
    server: VoiceServer,
    owner: String,
    open: Value,
}

impl Booth<'_> {
    fn agent(&self) -> anyhow::Result<Value> {
        let listed = self.client.get(self.cx.reader(), AGENTS)?.expect(200)?;
        Ok(listed.json()?.at("agents").at(0).clone())
    }

    fn change(&self, change: &Value) -> anyhow::Result<Reply> {
        self.client.put(self.cx.reader(), AGENT, change)
    }

    fn say(&self, open: &Value, frames: usize) -> anyhow::Result<Reply> {
        let ask = json!({"type": "text", "text": WORDS});
        let send = [Frame::Text(open.to_string()), Frame::Text(ask.to_string())];
        let talk = Talk {
            send: &send,
            frames,
            seconds: 10,
        };
        self.client.websocket(self.cx.reader(), LIVE, None, talk)
    }
}

fn talking(cx: &Context<'_>) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let (_, href) = cx.chapter()?;
    let booth = Booth {
        cx,
        client: cx.client.unrecorded()?,
        server: runtime.block_on(VoiceServer::realtime())?,
        owner: owner(cx),
        open: json!({"type": "open", "bookId": cx.book, "href": href, "offset": 0}),
    };
    connected(&booth)?;
    agreed(&booth)?;
    answered(&booth)?;
    kept(&booth)?;
    saved(&booth)?;
    switched(&booth)?;
    withheld(&booth)?;
    booth.client.delete(As::Cookie(&booth.owner), SERVICE)?.expect(204)?;
    denied(&booth.say(&booth.open, 4)?, "codex_voice_unavailable", NONE)
}

fn switched(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let turn = |to: &str| {
        let values = json!({"values": {"voice.talk": to}});
        booth.client.put(reader, PREFERENCES, &values)?.expect(200)
    };
    turn("off")?;
    let listed = booth.client.get(reader, AGENTS)?.expect(200)?;
    let listed = listed.json()?;
    ensure!(
        listed.at("off") == true && listed.at("agents").at(0).at("id") == "server",
        "{listed}"
    );
    let old = booth.client.get(reader, AVAILABILITY)?.expect(200)?;
    ensure!(old.json()?.at("code") == "voice_off", "{:?}", old.body);
    denied(&booth.say(&booth.open, 4)?, "voice_off", OFF)?;
    turn("on")?;
    let listed = booth.client.get(reader, AGENTS)?.expect(200)?;
    ensure!(listed.json()?.get("off").is_none(), "{}", listed.json()?);
    Ok(())
}

fn connected(booth: &Booth<'_>) -> anyhow::Result<()> {
    let owner = As::Cookie(&booth.owner);
    let address = format!("ws://{}/v1", booth.server.address());
    let put = |body: Value| booth.client.put(owner, SERVICE, &body);
    refused(
        &put(json!({"address": address, "key": "wrong"}))?,
        502,
        "voice_key_rejected",
    )?;
    let saved = put(json!({"address": address, "key": KEY}))?.expect(200)?;
    let shown = saved.json()?;
    ensure!(
        shown.at("hasKey") == true && *shown.at("address") == *address,
        "{shown}"
    );
    ensure!(!shown.to_string().contains(KEY), "the key came back");
    ensure!(shown.at("agents").at(0).at("id") == "server", "{shown}");
    let again = put(json!({"address": address, "model": "small", "voices": ["alto", "bass"]}))?.expect(200)?;
    ensure!(again.json()?.at("hasKey") == true, "a saved key was lost");
    refused(&put(json!({"address": "ws://127.0.0.1:9"}))?, 422, "voice_key_needed")?;
    let first = booth
        .client
        .put(owner, FIRST, &json!({"agent": "server"}))?
        .expect(200)?;
    ensure!(first.json()?.at("agent") == "server", "{}", first.json()?);
    let tried = booth.client.post(owner, TEST, &json!({}))?.expect(200)?;
    let tried = tried.json()?;
    ensure!(
        text(tried, "answer")?.contains("Mara left the key") && tried.at("spoken") == true,
        "{tried}"
    );
    let asked = booth.server.asked();
    let last = asked.last().context("nothing was asked")?;
    ensure!(*last == format!("/v1/realtime?model=small Bearer {KEY}"), "{last}");
    Ok(())
}

fn agreed(booth: &Booth<'_>) -> anyhow::Result<()> {
    let agent = booth.agent()?;
    let destination = text(&agent, "destination")?;
    ensure!(
        agent.at("allowed") == false && agent.at("paidBy") == "OWNER" && agent.at("typed") == true,
        "{agent}"
    );
    ensure!(booth.server.address().starts_with(&destination), "{agent}");
    let before = booth.server.asked().len();
    let words = format!(
        "To talk with {destination}, open Talk in the latest WordPerch and agree to send your voice to {destination}."
    );
    denied(&booth.say(&booth.open, 4)?, "voice_consent_required", &words)?;
    let old = booth.client.get(booth.cx.reader(), AVAILABILITY)?.expect(200)?;
    ensure!(
        old.json()?.at("available") == false && old.json()?.at("code") == "voice_consent_required",
        "{:?}",
        old.body
    );
    refused(
        &booth.change(&json!({"allowed": true, "destination": "elsewhere.home"}))?,
        409,
        "voice_destination_changed",
    )?;
    let agree = json!({"allowed": true, "destination": destination, "chosen": true, "voice": "bass"});
    let mut odd = agree.clone();
    if let Some(voice) = odd.get_mut("voice") {
        *voice = json!("nobody");
    }
    refused(&booth.change(&odd)?, 422, "invalid_voice_request")?;
    let early = booth
        .client
        .post(booth.cx.reader(), SAMPLE, &json!({"voice": "bass"}))?;
    refused(&early, 403, "voice_consent_required")?;
    let now = booth.change(&agree)?.expect(200)?;
    let now = now.json()?;
    ensure!(
        now.at("chosen") == "server" && now.at("agents").at(0).at("voice") == "bass",
        "{now}"
    );
    ensure!(
        booth.server.asked().len() == before,
        "something was sent before the reader agreed"
    );
    sampled(booth)
}

fn sampled(booth: &Booth<'_>) -> anyhow::Result<()> {
    let hear = |voice: &str| {
        let asked = json!({"voice": voice, "language": "en"});
        booth.client.post(booth.cx.reader(), SAMPLE, &asked)
    };
    let before = booth.server.asked().len();
    let bass = hear("bass")?.expect(200)?;
    ensure!(bass.raw.is_some_and(|(length, _)| length > 0), "a silent sample");
    ensure!(
        bass.header_values("content-type") == ["audio/pcm"],
        "{:?}",
        bass.headers
    );
    ensure!(booth.server.asked().len() == before + 1, "the voice wasn't asked");
    ensure!(hear("bass")?.expect(200)?.raw == bass.raw, "a kept sample changed");
    ensure!(
        booth.server.asked().len() == before + 1,
        "a kept sample was asked for again"
    );
    refused(&hear("nobody")?, 422, "invalid_voice_request")?;
    hear("alto")?.expect(200)?;
    let sent = booth.server.heard();
    let session = sent
        .iter()
        .rev()
        .find(|message| *message.at("type") == "session.update");
    let session = session.context("no session was asked for")?.to_string();
    ensure!(session.contains("alto"), "{session}");
    Ok(())
}

fn answered(booth: &Booth<'_>) -> anyhow::Result<()> {
    let plain = booth.say(&booth.open, 4)?;
    let frames = plain.json()?.at("frames");
    ensure!(*frames.at(0) == json!({"type": "connected"}), "{frames}");
    ensure!(
        frames.at(1).at("answer").is_null(),
        "an older app sees new fields: {frames}"
    );
    let mut open = booth.open.clone();
    if let Some(fields) = open.as_object_mut() {
        fields.insert("numbered".into(), json!(true));
        fields.insert("agent".into(), json!("server"));
        fields.insert("actions".into(), json!(["bookmark"]));
    }
    let numbered = booth.say(&open, 4)?;
    let frames = numbered.json()?.at("frames");
    ensure!(
        *frames.at(0) == json!({"type": "connected", "numbered": true, "actions": ["bookmark"]}),
        "{frames}"
    );
    ensure!(frames.at(1).at("answer") == 1, "{frames}");
    if let Some(fields) = open.as_object_mut() {
        fields.insert("live".into(), json!(true));
    }
    let live = booth.say(&open, 4)?;
    let frames = live.json()?.at("frames");
    ensure!(
        *frames.at(0) == json!({"type": "connected", "numbered": true, "actions": ["bookmark"], "live": true}),
        "{frames}"
    );
    if let Some(agent) = open.get_mut("agent") {
        *agent = json!("nobody");
    }
    let gone = booth.say(&open, 4)?;
    let first = gone.json()?.at("frames").at(0);
    ensure!(first.at("code") == "voice_agent_not_found", "{first}");
    let sent = booth.server.heard();
    let update = sent
        .iter()
        .rev()
        .find(|message| *message.at("type") == "session.update");
    let session = update.context("no session was asked for")?.to_string();
    ensure!(session.contains("bass") && session.contains("bookmark"), "{session}");
    Ok(())
}

fn kept(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let agent = booth.agent()?;
    ensure!(agent.at("allowed") == true && agent.at("saves") == false, "{agent}");
    let mut open = booth.open.clone();
    let mut set = |name: &str, value: Value| {
        if let Some(fields) = open.as_object_mut() {
            fields.insert(name.to_owned(), value);
        }
        open.clone()
    };
    set("numbered", json!(true));
    set("live", json!(true));
    let asked = set("saves", json!(true));
    let first = booth.say(&asked, 4)?.json()?.at("frames").at(0).clone();
    ensure!(
        first.at("code") == "voice_consent_required",
        "an agreement from before anything was saved was used: {first}"
    );
    let destination = text(&agent, "destination")?;
    let told = json!({"allowed": true, "destination": destination, "chosen": true, "voice": "bass", "saves": true});
    booth.change(&told)?.expect(200)?;
    ensure!(booth.agent()?.at("saves") == true, "the agreement wasn't kept");
    let talk = booth.say(&asked, 2)?;
    let frames = talk.json()?.at("frames");
    ensure!(frames.at(0).at("saves") == true, "{frames}");
    ensure!(frames.at(1).at("type") == "saved", "{frames}");
    let thread = text(frames.at(1), "thread")?;
    let chat = format!("/api/v2/me/ai/threads/{thread}");
    let page = booth.client.get(reader, &chat)?.expect(200)?;
    let line = page.json()?.at("messages").at(0);
    ensure!(
        line.at("role") == "reader" && line.at("parts").at(0).at("text") == WORDS,
        "{line}"
    );
    let again = booth.say(&set("thread", json!(thread)), 1)?;
    let first = again.json()?.at("frames").at(0);
    ensure!(first.at("type") == "connected", "{first}");
    let lost = booth.say(&set("thread", json!("nobody")), 4)?;
    let first = lost.json()?.at("frames").at(0);
    ensure!(first.at("code") == "ai_thread_not_found", "{first}");
    booth.client.delete(reader, &chat)?.expect(204)?;
    Ok(())
}

fn saved(booth: &Booth<'_>) -> anyhow::Result<()> {
    let reader = booth.cx.reader();
    let mut open = booth.open.clone();
    if let Some(fields) = open.as_object_mut() {
        fields.insert("numbered".into(), json!(true));
        fields.insert("tracked".into(), json!(true));
        fields.insert("actions".into(), json!(["bookmark"]));
    }
    let send = [
        Frame::Text(open.to_string()),
        Frame::Text(json!({"type": "listen"}).to_string()),
        Frame::Binary(speech("Please bookmark this page.", true)),
    ];
    let talk = Talk {
        send: &send,
        frames: 40,
        seconds: 5,
    };
    let reply = booth.client.websocket(reader, LIVE, None, talk)?;
    let frames = reply.json()?.at("frames");
    let outcome = frames
        .as_array()
        .and_then(|frames| frames.iter().find(|frame| *frame.at("type") == "outcome"))
        .with_context(|| format!("nothing was saved: {frames}"))?;
    ensure!(
        outcome.at("state") == "saved" && outcome.at("undo") == true,
        "{outcome}"
    );
    let path = format!("{DONE}/{}", text(outcome, "id")?);
    let found = booth.client.get(reader, &path)?.expect(200)?;
    let found = found.json()?;
    ensure!(
        found.at("action") == "bookmark" && found.at("undoable") == true && found.at("undone") == false,
        "{found}"
    );
    let other = booth
        .cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    let other = As::Cookie(&other);
    refused(&booth.client.get(other, &path)?, 404, "voice_action_not_found")?;
    refused(&booth.client.delete(other, &path)?, 404, "voice_action_not_found")?;
    signed_out(booth.cx, &Method::DELETE, &path, None)?;
    for turn in ["first", "repeated"] {
        let undone = booth.client.delete(reader, &path)?.expect(200)?;
        let undone = undone.json()?;
        ensure!(
            undone.at("undone") == true && undone.at("undoable") == false,
            "{turn}: {undone}"
        );
    }
    Ok(())
}

fn withheld(booth: &Booth<'_>) -> anyhow::Result<()> {
    let before = booth.server.asked().len();
    let mut far = booth.open.clone();
    if let Some(offset) = far.get_mut("offset") {
        *offset = json!(4_000_000);
    }
    let reply = booth.say(&far, 4)?;
    let first = reply.json()?.at("frames").at(0);
    ensure!(
        first.at("type") == "denied" && first.at("code") == "passage_out_of_reach",
        "{first}"
    );

    let path = format!("/api/v2/me/books/{}/intelligence", booth.cx.book);
    let change = |revision: i64, on: bool| {
        let change = json!({"revision": revision, "private": on});
        booth.client.put(booth.cx.reader(), &path, &change)
    };
    let mut revision = 0;
    while change(revision, true)?.status == 409 {
        ensure!(revision < 20, "the book's privacy never changed");
        revision += 1;
    }
    let refusal = booth.say(&booth.open, 4)?;
    change(revision + 1, false)?.expect(200)?;
    let first = refusal.json()?.at("frames").at(0);
    ensure!(first.at("code") == "book_private", "{first}");
    ensure!(booth.server.asked().len() == before, "a withheld passage was sent");
    let destination = text(&booth.agent()?, "destination")?;
    let withdrawn = booth.change(&json!({"allowed": false, "destination": destination}))?;
    ensure!(
        withdrawn.json()?.at("agents").at(0).at("allowed") == false,
        "{:?}",
        withdrawn.body
    );
    let refusal = booth.say(&booth.open, 4)?;
    let first = refusal.json()?.at("frames").at(0);
    ensure!(first.at("code") == "voice_consent_required", "{first}");
    Ok(())
}
