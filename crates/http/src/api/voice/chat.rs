use std::sync::Arc;

use wordperch_harness_api::{EarlierMessage, Speaker};
use wordperch_intelligence_api::rules::history::recalled;
use wordperch_intelligence_api::spaces::{Opened, SpacesCalls as _};
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::threads::{ACCOUNT_PREFIX, Threads as _, ThreadsCalls as _};
use wordperch_intelligence_api::voice::Open;
use wordperch_store::Error;
use wordperch_voice_api::VoiceAgent;

use crate::api::Api;
use crate::api::account::Stop;
use crate::api::ai::connected::picked_default;
use crate::api::ai::{account_ids, accounts, space};
use crate::hosts::{Saves, SharedAccounts};
use crate::{Ports, Services};

pub(in crate::api) async fn space<'a, S: Services>(
    api: &'a Arc<Api<S>>,
    reader: &str,
    book: &str,
    thread: Option<&str>,
    talk: &str,
) -> Option<(Opened<'a>, Option<String>)> {
    space::begin(api, reader, book).await.ok()?;
    let opened = api.ledgers.open(reader, thread.unwrap_or_default(), talk);
    let ledger = Arc::clone(&opened.ledger);
    let (reader, book) = (reader.to_owned(), book.to_owned());
    let known = api
        .db(move |store| store.read(|db| space::brief::<S>(db, &reader, &book, &ledger)))
        .await;
    Some((opened, known.ok().flatten()))
}

pub(in crate::api) async fn remembered<'a, S: Services>(
    api: &'a Arc<Api<S>>,
    reader: &str,
    open: &Open,
    saves: bool,
    talk: &str,
) -> Option<(Opened<'a>, Option<String>)> {
    let book = open.book.as_deref().filter(|_| saves)?;
    space(api, reader, book, open.thread.as_deref(), talk).await
}

pub(in crate::api) struct Past<S: Services> {
    pub(in crate::api) saves: Option<Saves<S>>,
    pub(in crate::api) earlier: Vec<EarlierMessage>,
    pub(in crate::api) model: Option<String>,
    pub(in crate::api) picks: Picks,
}

#[derive(Debug, Clone, Default)]
pub(in crate::api) struct Picks {
    pub(in crate::api) chosen: Option<ModelChoice>,
    pub(in crate::api) recent: Vec<ModelChoice>,
}

pub(in crate::api) async fn picks<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    thread: Option<String>,
) -> Result<Picks, Stop> {
    let threads = api.threads()?;
    let known: SharedAccounts<S> = Arc::new(accounts::<S>(reader.to_owned(), account_ids(api, reader).await?));
    let by_default = picked_default(api, reader).await?;
    let who = reader.to_owned();
    let (chosen, recent) = api
        .db(move |store| {
            store.read(|db| {
                let recent = S::AiThreads::recent(db, &who)?;
                let Some(thread) = thread else {
                    return Ok((None, recent));
                };
                let chosen = threads.page(db, &who, &thread, known.as_ref())?.thread.choice;
                Ok((chosen, recent))
            })
        })
        .await?;
    Ok(Picks {
        chosen: chosen.or(by_default),
        recent,
    })
}

pub(in crate::api) async fn past<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    open: &Open,
    agent: &dyn VoiceAgent,
) -> Result<Past<S>, Stop> {
    let account = Some(agent.about().provider.clone());
    let account = account.filter(|id| agent.abilities().hands_off && id.starts_with(ACCOUNT_PREFIX));
    let threads = api.threads()?;
    let ids = account_ids(api, reader).await?;
    if let Some(book) = open.book.as_deref().filter(|_| open.thread.is_some()) {
        space::begin(api, reader, book).await?;
    }
    let shared: SharedAccounts<S> = Arc::new(accounts::<S>(reader.to_owned(), ids));
    let (who, wanted, book) = (reader.to_owned(), open.thread.clone(), open.book.clone());
    let (reading, known) = (Arc::clone(&threads), Arc::clone(&shared));
    let (chosen, earlier, recent) = api
        .db(move |store| {
            store.read(|db| {
                let recent = S::AiThreads::recent(db, &who)?;
                let Some(thread) = wanted else {
                    return Ok((None, Vec::new(), recent));
                };
                let mut page = reading.page(db, &who, &thread, known.as_ref())?;
                if page.thread.book != book {
                    return Err(Error::Failure("ai_thread_not_found"));
                }
                let gone = S::AiSpaces::kept_out(db, &thread)?;
                page.messages.retain(|message| !gone.contains(&message.id));
                let fence = book
                    .as_deref()
                    .map(|book| S::AiSpaces::fence::<Ports<S>>(db, &who, book));
                let ahead = match fence.transpose()? {
                    Some(Some(fence)) => Some(S::AiSpaces::answers_ahead(db, &thread, &fence)?),
                    Some(None) => Some(page.messages.iter().map(|message| message.id.clone()).collect()),
                    None => None,
                };
                let earlier = recalled(&page.messages, ahead.as_ref());
                Ok((page.thread.choice, earlier, recent))
            })
        })
        .await?;
    let ours = |choice: &ModelChoice| account.as_deref() == Some(choice.account.as_str());
    let choice = chosen.iter().chain(&recent).find(|choice| ours(choice)).cloned();
    let picks = Picks {
        chosen: match chosen {
            Some(chosen) => Some(chosen),
            None => picked_default(api, reader).await?,
        },
        recent,
    };
    let choice = choice.or_else(|| account.clone().map(ModelChoice::account));
    Ok(Past {
        picks,
        model: choice.as_ref().and_then(|choice| choice.model.clone()),
        saves: open.saves.then_some(Saves::<S> {
            threads,
            accounts: shared,
            choice,
        }),
        earlier: earlier
            .into_iter()
            .map(|turn| EarlierMessage {
                speaker: if turn.by_reader {
                    Speaker::Reader
                } else {
                    Speaker::Agent
                },
                text: turn.text,
            })
            .collect(),
    })
}
