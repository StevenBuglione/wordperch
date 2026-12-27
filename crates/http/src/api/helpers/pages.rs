use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use sha2::{Digest as _, Sha256};
use wordperch_contract::types as t;
use wordperch_core::java::{Zone, zone_of};
use wordperch_creations_api::format::{Deed, Place};
use wordperch_creations_api::library::{Assistant, Drafted, Value};
use wordperch_creations_api::run::{Because, Kept, Language, Ran, Screen};
use wordperch_creations_api::{Creation, Creations as _};
use wordperch_helpers_api::{Because as Began, Chosen, Due, Ended, Helper, Helpers as _, State, Undo};
use wordperch_store::{Connection, Error, Result, now};

use super::library::Own;
use super::told::{Here, Said, lost};
use super::unread::{self, FAILED, shown};
use super::{Opened, diary, opened};
use crate::Services;
use crate::api::account::{Call, Stop, ok};
use crate::api::{Api, prepare};

const EXAMPLE_BOOKS: usize = 5;
const ROW_BOOKS: usize = 3;
const SHORT: usize = 60;
const LARGEST: usize = 16_384;
const MOST_CHANGES: usize = 40;
pub(super) const INVALID: &str = "invalid_helper";

#[derive(Debug)]
pub(super) enum Nobody {}

impl Assistant for Nobody {
    fn rows(
        &self,
        _: &wordperch_creations_api::format::Ask,
        _: &[String],
    ) -> std::result::Result<Vec<Drafted>, String> {
        match *self {}
    }

    fn carried(
        &self,
        _: &wordperch_creations_api::format::Ask,
        _: &[Drafted],
    ) -> std::result::Result<Vec<bool>, String> {
        match *self {}
    }
}

pub(super) struct Made {
    pub(super) example: Option<String>,
    pub(super) file: String,
    pub(super) chosen: Chosen,
    pub(super) creation: Creation,
}

impl Made {
    pub(super) fn said(&self) -> Said<'_> {
        Said {
            creation: &self.creation,
            file: &self.file,
            chosen: &self.chosen,
        }
    }

    pub(super) fn turned<S: Services>(
        self,
        changes: &[t::HelperChange],
        own: &Own<'_, S>,
        language: Language,
    ) -> Result<Self> {
        if changes.len() > MOST_CHANGES {
            return Err(Error::Failure(INVALID));
        }
        let Self {
            example,
            mut file,
            mut chosen,
            ..
        } = self;
        for change in changes {
            file = S::Creations::turned(&file, &mut chosen, &change.place, &change.value)
                .map_err(|_| Error::Failure(INVALID))?;
        }
        if let Some(named) = example
            .as_deref()
            .and_then(|example| S::Helpers::named(example, &file, &chosen, language))
        {
            file = named;
        }
        let creation = S::Creations::read(&file).map_err(|_| Error::Failure(INVALID))?;
        let made = Self {
            example,
            file,
            chosen,
            creation,
        };
        let lost = lost(own, made.said());
        own.sound()?;
        let missing = |change: &t::HelperChange| {
            let id = change.place.strip_prefix("choices.");
            id.is_some_and(|id| lost.iter().any(|lost| lost == id))
        };
        if changes.iter().any(missing) {
            return Err(Error::Failure(INVALID));
        }
        Ok(made)
    }

    pub(super) fn of<S: Services>(helper: &Helper) -> Result<Self> {
        let creation = S::Creations::read(&helper.file).map_err(|_| Error::Failure(FAILED))?;
        Ok(Self {
            example: helper.example.clone(),
            file: helper.file.clone(),
            chosen: helper.chosen.clone(),
            creation,
        })
    }
}

pub(super) fn made<S: Services>(example: &str, language: Language) -> Result<Made> {
    let all = S::Helpers::examples(language);
    let (_, file) = all
        .iter()
        .find(|(id, _)| *id == example)
        .ok_or(Error::Failure("helper_not_found"))?;
    let creation = S::Creations::read(file).map_err(|_| Error::Failure(FAILED))?;
    Ok(Made {
        example: Some(example.to_owned()),
        file: (*file).to_owned(),
        chosen: S::Creations::starts(&creation),
        creation,
    })
}

pub(super) fn fingerprint(made: &Made) -> String {
    let mut hasher = Sha256::new();
    hasher.update(made.file.as_bytes());
    for (id, value) in &made.chosen {
        let value = match value {
            Value::Text(text) | Value::Book(text) => text.clone(),
            Value::Number(number) | Value::Day(number) => number.to_string(),
            Value::YesNo(yes) => yes.to_string(),
        };
        hasher.update(format!("\n{id}={value}").as_bytes());
    }
    wordperch_crypto::tokens::to_hex(&hasher.finalize())
}

pub(super) fn tells(creation: &Creation) -> bool {
    let thens = creation.rules.iter().flat_map(|rule| &rule.then);
    thens.into_iter().any(|then| matches!(then.does, Deed::Message { .. }))
}

pub(in crate::api) fn allowed<S: Services>(db: &Connection, principal: &str) -> Result<()> {
    if S::Helpers::off(db, principal)? {
        return Err(Error::Failure("helpers_off"));
    }
    Ok(())
}

pub(super) fn zone<S: Services>(db: &Connection, principal: &str) -> Result<Zone> {
    let named = S::Helpers::reader(db, principal)?.zone;
    let named = named.and_then(|name| zone_of(&name).ok());
    Ok(named.unwrap_or_else(|| wordperch_core::java::zone(None)))
}

fn state(helper: &Helper, lost: &[String], closed: bool) -> t::HelperState {
    match helper.state {
        State::On if closed => t::HelperState::Paused,
        State::Paused => t::HelperState::Paused,
        State::Stopped => t::HelperState::Stopped,
        State::On if lost.is_empty() => t::HelperState::On,
        State::On => t::HelperState::Waiting,
    }
}

pub(super) fn ahead<S: Services>(here: &Here<'_, S>, said: Said<'_>, rule: &str, kept: &mut Kept) -> Result<Ran> {
    let asked = here.asked(said, kept, Because::Time, Screen::Own);
    let done = S::Creations::run(said.creation, rule, &asked, &here.own, None::<&Nobody>);
    here.own.sound()?;
    let ran = done.map_err(|_| Error::Failure(FAILED))?;
    drop(S::Creations::keep(said.creation, kept, &ran.changes));
    Ok(ran)
}

pub(super) const fn bare(card: &t::HelperCard) -> bool {
    card.books.is_empty() && card.quote.is_none()
}

impl Opened {
    pub(super) fn here<'a, S: Services>(&'a self, db: &'a Connection, zone: &'a Zone, today: i64) -> Here<'a, S> {
        let words = (self.language, self.pace);
        Here::new(db, (&self.reader, &self.view), zone, words, today)
    }

    pub(super) const fn screen(&self, on_tv: bool) -> Screen {
        if self.reader.device.is_some() {
            Screen::SharedTv { agreed: on_tv }
        } else {
            Screen::Own
        }
    }

    pub(super) fn check<S: Services>(&self, db: &Connection) -> Result<()> {
        if !prepare::still::<S>(db, &self.reader)? {
            return Err(Error::Failure("sign_in_required"));
        }
        allowed::<S>(db, &self.reader.grant.id)
    }

    pub(super) fn one<S: Services>(&self, db: &Connection, id: &str) -> Result<Helper> {
        let found = S::Helpers::one(db, &self.reader.grant.id, id)?;
        found
            .filter(|helper| self.reader.device.is_none() || helper.on_tv)
            .ok_or(Error::Failure("helper_not_found"))
    }

    fn announced<S: Services>(
        &self,
        db: &Connection,
        zone: &Zone,
        (said, screen): (Said<'_>, Screen),
        due: &Due,
        mut kept: Kept,
    ) -> Result<t::HelperCard> {
        let then = self.here::<S>(db, zone, due.day);
        ahead(&then, said, &due.rule, &mut kept)?;
        then.card(said, &kept, screen)
    }

    fn promised<S: Services>(
        &self,
        db: &Connection,
        zone: &Zone,
        shown: (Said<'_>, Screen),
        due: &Due,
        kept: Kept,
    ) -> Result<Option<t::HelperCard>> {
        match self.announced::<S>(db, zone, shown, due, kept) {
            Err(Error::Failure(FAILED)) => Ok(None),
            card => card.map(Some),
        }
    }

    pub(super) fn page<S: Services>(&self, db: &Connection, id: &str) -> Result<t::Helper> {
        self.check::<S>(db)?;
        let helper = self.one::<S>(db, id)?;
        let page = shown(self.whole::<S>(db, helper.clone()))?;
        Ok(page.unwrap_or_else(|| unread::page::<S>(helper, self.language)))
    }

    fn whole<S: Services>(&self, db: &Connection, helper: Helper) -> Result<t::Helper> {
        let made = Made::of::<S>(&helper)?;
        let said = made.said();
        let zone = zone::<S>(db, &helper.principal)?;
        let here = self.here::<S>(db, &zone, zone.day_of(now()));
        let lost = lost(&here.own, said);
        let id = &helper.id;
        let kept = S::Helpers::kept(db, id)?;
        let (sentences, also) = here.sentences(said, &lost)?;
        let written = diary::writes(said.creation).then(|| diary::shown::<S>(db, &here, &helper, &kept));
        let written = written.transpose()?;
        let closed = written.as_ref().and_then(|written| written.closed.clone());
        let state = state(&helper, &lost, closed.is_some());
        let due = match state {
            t::HelperState::On => S::Helpers::next(db, id)?,
            t::HelperState::Paused | t::HelperState::Waiting | t::HelperState::Stopped => None,
        };
        let next = due.as_ref().map(|due| here.moment(&zone, due.at));
        let mut card = here.card(said, &kept, self.screen(helper.on_tv))?;
        if bare(&card)
            && let (Some(due), Some(next)) = (due, &next)
        {
            let shown = (said, self.screen(helper.on_tv));
            if let Some(promised) = self.promised::<S>(db, &zone, shown, &due, kept)? {
                card = promised;
                card.books.iter_mut().for_each(|book| book.day = Some(next.clone()));
            }
        }
        card.diary = written.map(|written| written.card);
        Ok(t::Helper {
            fingerprint: Some(fingerprint(&made)),
            state,
            sentences,
            also,
            card,
            next,
            before: here.before(said.creation),
            may: here.may(said.creation),
            stopped: match state {
                t::HelperState::Stopped => Some(here.stopped()),
                t::HelperState::On | t::HelperState::Paused | t::HelperState::Waiting => closed,
            },
            messages: tells(said.creation).then_some(helper.messages),
            id: helper.id,
            example: helper.example,
            name: helper.name,
            icon: helper.icon,
            on_tv: helper.on_tv,
        })
    }

    fn row<S: Services>(
        &self,
        db: &Connection,
        here: &Here<'_, S>,
        zone: &Zone,
        helper: Helper,
    ) -> Result<t::HelperRow> {
        let made = Made::of::<S>(&helper)?;
        let said = made.said();
        let lost = lost(&here.own, said);
        let kept = S::Helpers::kept(db, &helper.id)?;
        let mut card = here.card(said, &kept, Screen::Own)?;
        let mut closed = false;
        if diary::writes(said.creation) {
            let written = diary::shown::<S>(db, here, &helper, &kept)?;
            closed = written.closed.is_some();
            let entry = written.card.entries.into_iter().next();
            let lines = entry.as_ref().and_then(|entry| entry.lines.last().cloned());
            card.quote = lines.map(|text| t::HelperQuote { text, book: None });
            card.books = entry.into_iter().map(|entry| entry.book).collect();
        }
        let state = state(&helper, &lost, closed);
        let newest = card.books.first().map(|book| book.title.clone());
        let due = match state {
            t::HelperState::On if newest.is_none() => S::Helpers::next(db, &helper.id)?,
            t::HelperState::On | t::HelperState::Paused | t::HelperState::Waiting | t::HelperState::Stopped => None,
        };
        let line = match state {
            t::HelperState::Waiting => here.question(said, &lost)?,
            t::HelperState::Stopped | t::HelperState::Paused => None,
            t::HelperState::On => newest
                .or_else(|| due.as_ref().map(|due| here.moment(zone, due.at)))
                .or_else(|| here.waits(said.creation)),
        };
        if bare(&card)
            && let Some(due) = &due
            && let Some(promised) = self.promised::<S>(db, zone, (said, Screen::Own), due, kept)?
        {
            card = promised;
        }
        Ok(t::HelperRow {
            state,
            line,
            books: card.books.into_iter().take(ROW_BOOKS).collect(),
            quote: card.quote.map(|quote| short(&quote.text)),
            id: helper.id,
            example: helper.example,
            name: helper.name,
            icon: helper.icon,
        })
    }

    fn list<S: Services>(&self, db: &Connection) -> Result<t::Helpers> {
        self.check::<S>(db)?;
        let principal = &self.reader.grant.id;
        let zone = zone::<S>(db, principal)?;
        let here = self.here::<S>(db, &zone, zone.day_of(now()));
        let own = S::Helpers::list(db, principal)?;
        let rows = own.into_iter().map(|helper| {
            let row = shown(self.row(db, &here, &zone, helper.clone()))?;
            Ok(row.unwrap_or_else(|| unread::row::<S>(helper, self.language)))
        });
        let helpers = rows.collect::<Result<Vec<_>>>()?;
        let books = here.pictured(here.own.some(EXAMPLE_BOOKS)?)?;
        let newest = here.own.highlights(EXAMPLE_BOOKS)?;
        let quote = newest.iter().find_map(|row| match row.get("quote") {
            Some(Value::Text(text)) => Some(short(text)),
            Some(Value::Number(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_)) | None => None,
        });
        let mut examples = Vec::new();
        for (id, _) in S::Helpers::examples(self.language) {
            let creation = made::<S>(id, self.language)?.creation;
            examples.push(t::HelperExample {
                id: (*id).to_owned(),
                name: creation.name,
                icon: creation.icon,
                books: books.clone(),
                quote: quote.clone(),
            });
        }
        Ok(t::Helpers { helpers, examples })
    }

    fn preview<S: Services>(&self, db: &Connection, asked: &t::HelperTry) -> Result<t::HelperPreview> {
        self.check::<S>(db)?;
        let zone = zone_of(&asked.zone).map_err(|_| Error::Failure(INVALID))?;
        let now = now();
        let today = self.here::<S>(db, &zone, zone.day_of(now));
        let made = made::<S>(&asked.example, self.language)?.turned(&asked.changes, &today.own, self.language)?;
        let said = made.said();
        let first = S::Helpers::first(said.creation, said.chosen, Some(&asked.zone), now);
        let here = self.here::<S>(
            db,
            &zone,
            first.as_ref().map_or_else(|| zone.day_of(now), |first| first.day),
        );
        let mut kept = Kept::new();
        let ran = first.as_ref().map(|first| ahead(&here, said, &first.rule, &mut kept));
        let ran = ran.transpose()?.unwrap_or_default();
        let found = first.is_none() && here.lately(said, &mut kept)?;
        let lost = lost(&here.own, said);
        let mut card = here.card(said, &kept, Screen::Own)?;
        card.empty = card.empty.filter(|_| lost.is_empty());
        card.books.iter_mut().for_each(|book| book.day = None);
        let others = ran.others.iter().filter_map(|row| match row.get("book") {
            Some(Value::Book(book)) => Some((book.clone(), None)),
            Some(Value::Text(_) | Value::Number(_) | Value::Day(_) | Value::YesNo(_)) | None => None,
        });
        if !card.books.is_empty() {
            card.books.extend(here.books(others.collect())?);
        }
        let written = diary::writes(said.creation);
        if written {
            card.diary = Some(diary::unwritten::<S>(db, &self.reader.grant.id, &here, said)?);
        }
        let (sentences, also) = here.sentences(said, &lost)?;
        Ok(t::HelperPreview {
            example: asked.example.clone(),
            sentences,
            also,
            title: match (written, found) {
                (true, _) => here.unwritten(),
                (false, true) => here.found(),
                (false, false) => here.first(said.creation),
            },
            card,
            fits: first.and_then(|_| i64::try_from(ran.fits).ok()),
            fits_words: here.one_of(ran.fits),
            may: here.may(said.creation),
            fingerprint: fingerprint(&made),
            name: made.creation.name,
            icon: made.creation.icon,
        })
    }

    pub(super) fn history<S: Services>(&self, db: &Connection, id: &str) -> Result<t::HelperHistory> {
        self.check::<S>(db)?;
        let helper = self.one::<S>(db, id)?;
        let zone = zone::<S>(db, &helper.principal)?;
        let here = self.here::<S>(db, &zone, zone.day_of(now()));
        let mut runs = Vec::new();
        for run in S::Helpers::runs(db, &helper.principal, id)? {
            runs.push(t::HelperRun {
                when: here.moment(&zone, run.at),
                pressed: run.because == Began::Press,
                ended: match run.ended {
                    Ended::Done => t::HelperRunEnded::Done,
                    Ended::Nothing => t::HelperRunEnded::Nothing,
                    Ended::Missed => t::HelperRunEnded::Missed,
                    Ended::Waiting => t::HelperRunEnded::Waiting,
                    Ended::Failed => t::HelperRunEnded::Failed,
                },
                books: here.books(run.books.into_iter().map(|book| (book, None)).collect())?,
                message: run.message,
                told: run.told,
                undo: match run.undo {
                    Undo::Nothing => t::HelperRunUndo::Nothing,
                    Undo::Possible => t::HelperRunUndo::Possible,
                    Undo::Done => t::HelperRunUndo::Done,
                },
                id: run.id,
            });
        }
        let mut versions = Vec::new();
        for version in S::Helpers::versions(db, &helper.principal, id)? {
            let Ok(creation) = S::Creations::read(&version.file) else {
                continue;
            };
            let said = Said {
                creation: &creation,
                file: &version.file,
                chosen: &version.chosen,
            };
            versions.push(t::HelperVersion {
                version: version.version,
                when: here.moment(&zone, version.made_at),
                sentence: here.in_words(said)?,
                now: version.version == helper.version,
            });
        }
        Ok(t::HelperHistory { runs, versions })
    }

    fn on_home<S: Services>(
        &self,
        db: &Connection,
        here: &Here<'_, S>,
        helper: Helper,
    ) -> Result<Option<t::HomeHelper>> {
        let made = Made::of::<S>(&helper)?;
        let said = made.said();
        if !said.creation.shows.iter().any(|show| show.at == Place::Home) || !lost(&here.own, said).is_empty() {
            return Ok(None);
        }
        let kept = S::Helpers::kept(db, &helper.id)?;
        let card = here.card(said, &kept, self.screen(helper.on_tv))?;
        Ok((!bare(&card)).then_some(t::HomeHelper {
            id: helper.id,
            example: helper.example,
            name: helper.name,
            icon: helper.icon,
            card,
        }))
    }

    pub(super) fn cards<S: Services>(&self, db: &Connection, zone: &Zone, day: i64) -> Result<Vec<t::HomeHelper>> {
        let here = self.here::<S>(db, zone, day);
        let tv = self.reader.device.is_some();
        let mut cards = Vec::new();
        for helper in S::Helpers::list(db, &self.reader.grant.id)? {
            if helper.state != State::On || (tv && !helper.on_tv) {
                continue;
            }
            cards.extend(shown(self.on_home(db, &here, helper))?.flatten());
        }
        Ok(cards)
    }
}

fn short(text: &str) -> String {
    if text.chars().count() <= SHORT {
        return text.to_owned();
    }
    let cut: String = text.chars().take(SHORT).collect();
    let whole = cut.rsplit_once(' ').map_or(cut.as_str(), |(whole, _)| whole);
    format!("{}…", whole.trim_end_matches([',', ';', ':', '.', ' ']))
}

pub(super) async fn page_of<S: Services>(
    api: &Arc<Api<S>>,
    opened: Opened,
    id: String,
) -> std::result::Result<Response, Stop> {
    let page = api.db(move |store| store.read(|db| opened.page::<S>(db, &id))).await?;
    Ok(ok(&page))
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> std::result::Result<Response, Stop> {
    let opened = opened(api, parts, false).await?;
    let list = api.db(move |store| store.read(|db| opened.list::<S>(db))).await?;
    Ok(ok(&list))
}

pub(super) async fn page<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
) -> std::result::Result<Response, Stop> {
    let opened = opened(api, parts, false).await?;
    page_of(api, opened, id).await
}

pub(super) async fn history<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    id: String,
) -> std::result::Result<Response, Stop> {
    let opened = opened(api, parts, false).await?;
    let history = api
        .db(move |store| store.read(|db| opened.history::<S>(db, &id)))
        .await?;
    Ok(ok(&history))
}

pub(super) async fn preview<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> std::result::Result<Response, Stop> {
    super::super::ai::trust(api, &call.parts)?;
    let asked: t::HelperTry = call.json(LARGEST, INVALID).await.map_err(super::super::ai::again)?;
    let opened = opened(api, &call.parts, false).await?;
    let preview = api
        .db(move |store| store.read(|db| opened.preview::<S>(db, &asked)))
        .await?;
    Ok(ok(&preview))
}
