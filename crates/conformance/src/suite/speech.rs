use anyhow::{Context as _, ensure};
use serde_json::{Value, json};
use wordperch_testkit::speech::{FIRST, KEY, LAST, Reply as Answers, Service as _, SpeechService, VOICE};

use super::plugins::{owner, tv};
use super::{Context, Scenario, refused, text};
use crate::client::{As, Client, Reply};
use crate::json::Lookup as _;

const SERVICE: &str = "/api/v2/admin/speech";
const SPEAKERS: &str = "/api/v2/me/speech";
const SPEAKER: &str = "/api/v2/me/speech/server";
const VOICES: &str = "/api/v2/me/speech/server/voices";
const READINGS: &str = "/api/v2/me/speech/server/readings";
const TIMED: &str = "/api/v2/me/speech/server/readings/timed";
const USAGE: &str = "/api/v2/me/intelligence/usage";
const PASSAGE: usize = 12;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a speech service is the owner's to connect",
            run: refusals,
        },
        Scenario {
            name: "a reader hears a passage after agreeing to where it goes",
            run: reading,
        },
    ]
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let owner = As::Cookie(&owner);
    let service = json!({"address": "http://127.0.0.1:9", "key": "synthetic"});
    for who in [As::Nobody, cx.reader()] {
        ensure!(cx.client.get(who, SERVICE)?.status >= 401, "read by a reader");
        ensure!(cx.client.put(who, SERVICE, &service)?.status >= 401, "set by a reader");
        ensure!(cx.client.delete(who, SERVICE)?.status >= 401, "removed by a reader");
    }
    let none = cx.client.get(owner, SERVICE)?.expect(200)?;
    ensure!(none.json()?.at("address") == "", "{}", none.json()?);
    refused(
        &cx.client
            .put(owner, SERVICE, &json!({"address": "file:///etc/passwd"}))?,
        422,
        "speech_address_refused",
    )?;
    refused(&cx.client.put(owner, SERVICE, &service)?, 503, "speech_unavailable")?;
    refused(
        &cx.client
            .put(owner, SERVICE, &json!({"adress": "http://127.0.0.1:9"}))?,
        400,
        "invalid_speech_service",
    )?;
    let speakers = cx.client.get(cx.reader(), SPEAKERS)?.expect(200)?;
    ensure!(*speakers.json()? == json!({"speakers": []}), "{}", speakers.json()?);
    ensure!(cx.client.get(As::Nobody, SPEAKERS)?.status == 401, "listed for nobody");
    refused(&cx.client.get(cx.reader(), VOICES)?, 404, "speaker_not_found")?;
    refused(
        &cx.client.put(
            cx.reader(),
            SPEAKER,
            &json!({"allowed": true, "destination": "elsewhere"}),
        )?,
        404,
        "speaker_not_found",
    )?;
    Ok(())
}

struct Desk<'a> {
    cx: &'a Context<'a>,
    client: Client,
    service: SpeechService,
    owner: String,
    passage: Value,
}

impl Desk<'_> {
    fn read(&self, path: &str, who: As<'_>) -> anyhow::Result<Reply> {
        self.client.post(who, path, &self.passage)
    }

    fn speaker(&self) -> anyhow::Result<Value> {
        let listed = self.client.get(self.cx.reader(), SPEAKERS)?.expect(200)?;
        Ok(listed.json()?.at("speakers").at(0).clone())
    }

    fn receipts(&self) -> anyhow::Result<Vec<Value>> {
        let listed = self.client.get(self.cx.reader(), USAGE)?.expect(200)?;
        let all = listed.json()?.as_array().context("no list of receipts")?;
        Ok(all
            .iter()
            .filter(|one| one.at("task") == "read_aloud")
            .cloned()
            .collect())
    }

    fn agree(&self, destination: &str) -> anyhow::Result<Reply> {
        self.client.put(
            self.cx.reader(),
            SPEAKER,
            &json!({"allowed": true, "destination": destination}),
        )
    }
}

fn reading(cx: &Context<'_>) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let (edition, href) = cx.chapter()?;
    let desk = Desk {
        cx,
        client: cx.client.unrecorded()?,
        service: runtime.block_on(SpeechService::start())?,
        owner: owner(cx),
        passage: json!({
            "edition": edition, "href": href, "start": 0, "end": PASSAGE, "voice": VOICE, "speedPercent": 125,
        }),
    };
    connected(&desk)?;
    agreed(&desk)?;
    heard(&desk)?;
    bounded(&desk)?;
    kept_private(&desk)?;
    moved(&desk, &runtime)?;
    desk.client.delete(As::Cookie(&desk.owner), SERVICE)?.expect(204)?;
    refused(&desk.read(READINGS, cx.reader())?, 404, "speaker_not_found")
}

fn connected(desk: &Desk<'_>) -> anyhow::Result<()> {
    let owner = As::Cookie(&desk.owner);
    let address = desk.service.address();
    refused(
        &desk
            .client
            .put(owner, SERVICE, &json!({"address": address, "key": "wrong"}))?,
        502,
        "speech_key_rejected",
    )?;
    let saved = desk
        .client
        .put(owner, SERVICE, &json!({"address": address, "key": KEY}))?
        .expect(200)?;
    let shown = saved.json()?;
    ensure!(shown.at("hasKey") == true && shown.at("address") == address, "{shown}");
    ensure!(!shown.to_string().contains(KEY), "the key came back");
    let again = desk
        .client
        .put(owner, SERVICE, &json!({"address": address, "model": "small"}))?
        .expect(200)?;
    ensure!(again.json()?.at("hasKey") == true, "a saved key was lost");
    refused(
        &desk
            .client
            .put(owner, SERVICE, &json!({"address": "http://127.0.0.1:9"}))?,
        422,
        "speech_key_needed",
    )
}

fn agreed(desk: &Desk<'_>) -> anyhow::Result<()> {
    let reader = desk.cx.reader();
    let speaker = desk.speaker()?;
    let destination = text(&speaker, "destination")?;
    ensure!(
        speaker.at("allowed") == false && speaker.at("paidBy") == "OWNER",
        "{speaker}"
    );
    ensure!(desk.service.address().ends_with(&destination), "{speaker}");
    let voices = desk.client.get(reader, VOICES)?.expect(200)?;
    ensure!(
        voices.json()?.at("voices").at(0).at("id") == VOICE,
        "{}",
        voices.json()?
    );
    refused(&desk.read(READINGS, reader)?, 403, "speech_consent_required")?;
    refused(&desk.agree("elsewhere.home")?, 409, "speech_destination_changed")?;
    let now = desk.agree(&destination)?.expect(200)?;
    ensure!(
        now.json()?.at("speakers").at(0).at("allowed") == true,
        "{}",
        now.json()?
    );
    ensure!(
        desk.service.asked().is_empty(),
        "text was sent before the reader agreed"
    );
    ensure!(desk.receipts()?.is_empty(), "a refused passage has a receipt");
    Ok(())
}

fn heard(desk: &Desk<'_>) -> anyhow::Result<()> {
    desk.service.replies(Answers::Audio);
    let tv = tv(desk.cx)?;
    for (path, who) in [
        (READINGS.to_owned(), desk.cx.reader()),
        (READINGS.replace("/me/", "/display/me/"), As::Cookie(&tv)),
    ] {
        desk.service.finishes();
        let audio = desk.read(&path, who)?.expect(200)?;
        ensure!(
            audio.header_values("content-type") == ["audio/mpeg"],
            "{:?}",
            audio.headers
        );
        ensure!(
            audio.raw.map(|(length, _)| length) == Some(FIRST.len() + LAST.len()),
            "{:?}",
            audio.raw
        );
    }
    for (path, who) in [
        (TIMED.to_owned(), desk.cx.reader()),
        (TIMED.replace("/me/", "/display/me/"), As::Cookie(&tv)),
    ] {
        desk.service.finishes();
        let parts = desk.read(&path, who)?.expect(200)?;
        let kind = parts.header_values("content-type");
        ensure!(
            kind.first()
                .is_some_and(|kind| kind.starts_with("multipart/mixed; boundary=")),
            "{kind:?}"
        );
        let length = parts.raw.map_or(0, |(length, _)| length);
        ensure!(length > FIRST.len() + LAST.len(), "{:?}", parts.raw);
    }
    let asked = desk.service.asked();
    let sent: Value = serde_json::from_str(asked.first().context("nothing was sent")?)?;
    let words = text(&sent, "input")?;
    ensure!(words.encode_utf16().count() == PASSAGE, "{sent}");
    ensure!(sent.at("speed") == 1.25 && sent.at("model") == "small", "{sent}");
    told(desk, &asked)
}

fn told(desk: &Desk<'_>, asked: &[String]) -> anyhow::Result<()> {
    let mut characters = 0;
    for one in asked {
        let words = text(&serde_json::from_str(one)?, "input")?;
        characters += words.chars().count();
    }
    let receipts = desk.receipts()?;
    ensure!(receipts.len() == 1, "{receipts:?}");
    let receipt = receipts.first().context("no receipt")?;
    let aloud = receipt.at("aloud");
    ensure!(*aloud.at("characters") == json!(characters), "{receipt}");
    ensure!(
        aloud.at("paidBy") == "OWNER" && receipt.at("charge") == "unknown",
        "{receipt}"
    );
    let destination = text(receipt, "destination")?;
    ensure!(desk.service.address().ends_with(&destination), "{receipt}");
    ensure!(!text(aloud, "book")?.is_empty(), "{receipt}");
    let sent: Value = serde_json::from_str(asked.first().context("nothing was sent")?)?;
    let words = text(&sent, "input")?;
    ensure!(
        !receipt.to_string().contains(words.trim()),
        "the receipt has the book's text"
    );
    let theirs = desk.client.get(As::Cookie(&desk.owner), USAGE)?;
    ensure!(theirs.status >= 401, "a reader's receipts were shown to the owner");
    Ok(())
}

fn bounded(desk: &Desk<'_>) -> anyhow::Result<()> {
    let sent = desk.service.asked().len();
    for (field, value) in [
        ("end", json!(4_000_000)),
        ("end", json!(0)),
        ("speedPercent", json!(900)),
    ] {
        let mut odd = desk.passage.clone();
        if let Some(slot) = odd.get_mut(field) {
            *slot = value;
        }
        refused(
            &desk.client.post(desk.cx.reader(), READINGS, &odd)?,
            422,
            "invalid_speech_request",
        )?;
    }
    let mut own = desk.passage.clone();
    if let Some(fields) = own.as_object_mut() {
        fields.insert("text".to_owned(), json!("Anything at all"));
    }
    refused(
        &desk.client.post(desk.cx.reader(), READINGS, &own)?,
        400,
        "invalid_speech_request",
    )?;
    ensure!(desk.service.asked().len() == sent, "a refused passage was sent");
    Ok(())
}

fn kept_private(desk: &Desk<'_>) -> anyhow::Result<()> {
    let sent = desk.service.asked().len();
    let path = format!("/api/v2/me/books/{}/intelligence", desk.cx.book);
    let change = |revision: i64, on: bool| {
        desk.client
            .put(desk.cx.reader(), &path, &json!({"revision": revision, "private": on}))
    };
    let mut revision = 0;
    while change(revision, true)?.status == 409 {
        ensure!(revision < 20, "the book's privacy never changed");
        revision += 1;
    }
    let refusal = desk.read(READINGS, desk.cx.reader())?;
    change(revision + 1, false)?.expect(200)?;
    refused(&refusal, 403, "book_private")?;
    ensure!(desk.service.asked().len() == sent, "a private book was sent");
    told(desk, &desk.service.asked())?;
    Ok(())
}

fn moved(desk: &Desk<'_>, runtime: &tokio::runtime::Runtime) -> anyhow::Result<()> {
    let other = runtime.block_on(SpeechService::start())?;
    desk.client
        .put(
            As::Cookie(&desk.owner),
            SERVICE,
            &json!({"address": other.address(), "key": KEY}),
        )?
        .expect(200)?;
    ensure!(
        desk.speaker()?.at("allowed") == false,
        "agreeing to one address covered another"
    );
    refused(&desk.read(READINGS, desk.cx.reader())?, 403, "speech_consent_required")?;
    ensure!(other.asked().is_empty(), "text went to an address the reader never saw");
    Ok(())
}
