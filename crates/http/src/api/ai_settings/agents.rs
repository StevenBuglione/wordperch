mod told;

use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::agent_tokens::AgentTokensCalls as _;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_core::utf16;
use wordperch_intelligence_api::agent_tokens::Change;
use wordperch_intelligence_api::agent_tokens::Input;

use wordperch_store::now;

use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Private, Stop, early, library, no_content, ok, trusted, untrusted};
use crate::api::support::{cookie, language, private_json};

const READER_COOKIE: &str = "wordperch-reader";

type Answer = (Private, Result<Response, Stop>);

async fn principal<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    library(api).await?;
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    let grant = api
        .db(move |store| S::AccountsReader::signed_in(store, token.as_deref(), false, now()))
        .await?;
    Ok(grant.id)
}

fn token_id(id: &str) -> Result<(), Stop> {
    early(if utf16::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(Stop::Fail(wordperch_store::Error::Failure("agent_token_not_found")))
    })
}

pub(super) async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Answer {
    let answer = async {
        let principal = early(principal(api, parts).await)?;
        let mut list = api
            .db(move |store| store.read(|db| S::AiAgentTokens::list(db, &principal)))
            .await?;
        let language = language(parts);
        list.tokens = list
            .tokens
            .into_iter()
            .map(|token| told::told(token, language))
            .collect();
        Ok(ok(&list))
    };
    (Private::Before, answer.await)
}

pub(super) async fn create<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Answer {
    let answer = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = early(principal(api, &call.parts).await)?;
        let input: Input = super::object(call, 1000, "invalid_agent_token").await?;
        let created = api
            .db(move |store| {
                store.write(|tx| S::AiAgentTokens::create(tx, &principal, &input.label, input.allow_changes, now()))
            })
            .await?;
        Ok(private_json(StatusCode::CREATED, &created))
    };
    (Private::Before, answer.await)
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Answer {
    let answer = async {
        if !trusted(api, &call.parts) {
            return Err(untrusted());
        }
        let principal = early(principal(api, &call.parts).await)?;
        token_id(&id)?;
        let change: Change = super::object(call, 200, "invalid_agent_token").await?;
        let token = api
            .db(move |store| {
                store.write(|tx| S::AiAgentTokens::allow_changes(tx, &principal, &id, change.allow_changes))
            })
            .await?;
        Ok(ok(&told::told(token, language(&call.parts))))
    };
    (Private::Before, answer.await)
}

pub(super) async fn revoke<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Answer {
    let answer = async {
        if !trusted(api, parts) {
            return Err(untrusted());
        }
        let principal = principal(api, parts).await?;
        token_id(&id)?;
        api.db(move |store| store.write(|tx| S::AiAgentTokens::revoke(tx, &principal, &id, now())))
            .await?;
        Ok(no_content())
    };
    (Private::After, answer.await)
}
