use std::sync::Arc;

use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_address_api::{Addresses as _, Phase, Reach, Refusal, Status};
use wordperch_contract::types as t;
use wordperch_manager_api::Code;
use wordperch_store::now;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, sent_from_here};
use super::support::error;
use crate::Services;

const LARGEST: usize = 1024;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Show,
    Choose,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local != "admin/server-address" {
        return None;
    }
    match *method {
        Method::GET => Some(Route::Show),
        Method::PUT => Some(Route::Choose),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Show => Ok(ok(&shown(api.address.status(), now()))),
        Route::Choose => choose(api, &mut call).await,
    };
    Ok(finish(Private::After, result))
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let address = api.address.clone();
    let restart = api.config.upkeep.restart.clone();
    drop(tokio::spawn(async move {
        address.serve(move || restart.ask()).await;
    }));
}

async fn choose<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let choice: t::AddressChoice = call.json(LARGEST, "invalid_address_choice").await?;
    let reach = choice.reach.map(|reach| match reach {
        t::AddressReach::Private => Reach::Private,
        t::AddressReach::Public => Reach::Public,
    });
    let address = api.address.clone();
    let turned = tokio::task::spawn_blocking(move || address.turn(reach))
        .await
        .map_err(|_| refused(Refusal::NotKept))?;
    turned.map(|status| ok(&shown(status, now()))).map_err(refused)
}

fn refused(refusal: Refusal) -> Stop {
    let (status, code) = match refusal {
        Refusal::Unavailable => (StatusCode::CONFLICT, "address_not_offered"),
        Refusal::AddressExists => (StatusCode::CONFLICT, "address_exists"),
        Refusal::NotKept => (StatusCode::SERVICE_UNAVAILABLE, "address_not_kept"),
    };
    Stop::Reply(error(status, code))
}

fn shown(status: Status, now: i64) -> t::ServerAddress {
    let ends_soon = status.ends_soon(now);
    t::ServerAddress {
        available: status.available,
        own_address: status.own_address,
        reach: status.reach.map(|reach| match reach {
            Reach::Private => t::AddressReach::Private,
            Reach::Public => t::AddressReach::Public,
        }),
        phase: match status.phase {
            Phase::Off => t::AddressPhase::Off,
            Phase::Starting => t::AddressPhase::Starting,
            Phase::SignIn => t::AddressPhase::SignIn,
            Phase::Approve => t::AddressPhase::Approve,
            Phase::ApprovePublic => t::AddressPhase::ApprovePublic,
            Phase::Certificate => t::AddressPhase::Certificate,
            Phase::Checking => t::AddressPhase::Checking,
            Phase::Ready => t::AddressPhase::Ready,
            Phase::Trouble => t::AddressPhase::Trouble,
        },
        percent: i64::from(status.percent),
        link: status.link,
        origin: status.origin,
        problem: status.trouble.map(|trouble| {
            let code = Code::from(trouble);
            t::AddressProblem {
                code: code.name(),
                cause: code.cause().to_owned(),
                needs_person: code.needs_person(),
            }
        }),
        signed_in_until: status.signed_in_until,
        ends_soon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_is_named_as_in_the_list_of_problems() {
        for refusal in [Refusal::Unavailable, Refusal::AddressExists, Refusal::NotKept] {
            let Stop::Reply(reply) = refused(refusal) else {
                panic!("no reply for {refusal:?}");
            };
            assert!(reply.status().is_client_error() || reply.status().is_server_error());
        }
        assert_eq!(Code::from(Refusal::AddressExists).name(), "address_exists");
        assert_eq!(Code::from(Refusal::Unavailable).name(), "address_not_offered");
        assert_eq!(Code::from(Refusal::NotKept).name(), "address_not_kept");
    }

    #[test]
    fn trouble_is_told_with_its_cause() {
        let shown = shown(
            Status {
                available: true,
                reach: Some(Reach::Private),
                phase: Phase::Trouble,
                trouble: Some(wordperch_address_api::Trouble::SignInEnded),
                ..Status::default()
            },
            0,
        );
        let problem = shown.problem.unwrap();
        assert_eq!(problem.code, "tailscale_sign_in_ended");
        assert!(problem.needs_person && problem.cause.ends_with('.'));
    }
}
