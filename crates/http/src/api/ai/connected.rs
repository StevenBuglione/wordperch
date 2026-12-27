use std::sync::Arc;

use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::preferences::PreferencesCalls as _;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_providers_api::AccountStatus;
use wordperch_providers_api::readers::ReaderProviders as _;
use wordperch_providers_api::routes::{ACCOUNT_PREFIX, AccountRoute as _};
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::running;
use crate::Services;
use crate::hosts::AccountRoute;

const AUTOMATIC: &str = "auto";
const SOURCES_ONLY: &str = "source";

pub(in crate::api) async fn connected<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
) -> Result<Option<ModelChoice>, Stop> {
    let user = reader.to_owned();
    let settings = api
        .db(move |store| store.read(|db| S::AiPreferences::read(db, &user)))
        .await?
        .settings;
    first_connected(api, reader, &settings.default_model, None).await
}

pub(in crate::api) async fn picked_default<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
) -> Result<Option<ModelChoice>, Stop> {
    let user = reader.to_owned();
    let settings = api
        .db(move |store| store.read(|db| S::AiPreferences::read(db, &user)))
        .await?
        .settings;
    let picked = Some(settings.default_model).filter(|choice| choice.starts_with(ACCOUNT_PREFIX));
    Ok(picked.map(ModelChoice::account))
}

pub(in crate::api) async fn why_nobody_answers<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Error {
    match picked_default(api, reader).await {
        Ok(Some(_)) => Error::Failure("intelligence_account_required"),
        _ => Error::Failure("ai_model_required"),
    }
}

pub(in crate::api) async fn standing_account<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    routes: &[Arc<AccountRoute<S>>],
) -> Result<Option<String>, Stop> {
    let user = reader.to_owned();
    let settings = api
        .db(move |store| store.read(|db| S::AiPreferences::read(db, &user)))
        .await?
        .settings;
    let wanted = settings.default_model;
    if wanted == SOURCES_ONLY {
        return Ok(None);
    }
    for route in routes {
        let chosen = wanted == AUTOMATIC || route.choice_id() == wanted;
        let answers = route.tasks().iter().any(|task| task == "ask");
        if chosen && answers && matches!(route.connections().status(reader).await, Ok(AccountStatus::Connected)) {
            return Ok(Some(route.choice_id()));
        }
    }
    Ok(None)
}

pub(in crate::api) async fn choice_for<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    book: Option<&str>,
    task: &str,
    requested: Option<String>,
) -> Result<Option<String>, Stop> {
    let (user, about) = (reader.to_owned(), book.map(str::to_owned));
    let (settings, private) = api
        .db(move |store| {
            store.read(|db| {
                let settings = S::AiPreferences::read(db, &user)?.settings;
                let private = S::AiLedger::privacy(db, &user, about.as_deref())?.1;
                Ok((settings, private))
            })
        })
        .await?;
    let for_task = settings.tasks.get(task).and_then(|choice| choice.as_str());
    let picked = |choice: &&str| *choice != AUTOMATIC;
    if let Some(choice) = requested.as_deref().filter(picked).or(for_task.filter(picked)) {
        if choice.starts_with(ACCOUNT_PREFIX) && !private {
            still_connected::<S>(&running::routes_for(api, reader).await?, reader, choice).await?;
        }
        return Ok(Some(choice.to_owned()));
    }
    if private {
        return Ok(Some(SOURCES_ONLY.to_owned()));
    }
    let found = first_connected(api, reader, &settings.default_model, Some(task)).await?;
    Ok(found.map(|choice| choice.account).or(requested))
}

pub(in crate::api) async fn still_connected<S: Services>(
    routes: &[Arc<AccountRoute<S>>],
    reader: &str,
    picked: &str,
) -> Result<(), Stop> {
    let gone = match routes.iter().find(|route| route.choice_id() == picked) {
        Some(route) => matches!(
            route.connections().status(reader).await,
            Ok(AccountStatus::SignedOut | AccountStatus::OtherAccount)
        ),
        None => true,
    };
    if gone {
        return Err(Error::Failure("intelligence_account_required").into());
    }
    Ok(())
}

async fn first_connected<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    preferred: &str,
    task: Option<&str>,
) -> Result<Option<ModelChoice>, Stop> {
    let mut routes = running::routes_for(api, reader).await?;
    if preferred.starts_with(ACCOUNT_PREFIX) {
        still_connected::<S>(&routes, reader, preferred).await?;
        return Ok(Some(ModelChoice::account(preferred.to_owned())));
    }
    routes.sort_by_key(|route| task.is_some_and(|task| !route.tasks().iter().any(|t| t == task)));
    for route in routes {
        if matches!(route.connections().status(reader).await, Ok(AccountStatus::Connected)) {
            return Ok(Some(ModelChoice::account(route.choice_id())));
        }
    }
    Ok(None)
}
