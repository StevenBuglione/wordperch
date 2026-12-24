use std::sync::Arc;
use std::time::Instant;

use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::Call;
use wordperch_mcp_api::tokens::AgentAccess;
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_signals::event::{AgentTool, Outcome, Tool};
use wordperch_signals::{Label, Trace, send, turn};
use wordperch_store::Error;

use super::super::super::Api;
use super::super::super::account::Stop;
use super::turn::turn as answered;
use super::{Fail, run, told};
use crate::Services;

pub(in super::super) async fn turn<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, call: &Call) -> String {
    let trace = turn::trace_of(&grant.turn).map(|trace| trace.child());
    let started = Instant::now();
    let work = answered(api, grant, call);
    let answer = match &trace {
        Some(trace) => trace.clone().scope(work).await,
        None => work.await,
    };
    let detail = trace.as_ref().and_then(Trace::development);
    let arguments = detail.and_then(|_| Json::Object(call.arguments.clone()).to_json().ok());
    Tool {
        tool: Label::new(call.tool.name),
        outcome: if answer.contains("\"isError\":true") {
            Outcome::Refused
        } else {
            Outcome::Done
        },
        took: started.elapsed(),
        arguments: arguments.as_deref().unwrap_or_default(),
        result: &answer,
    }
    .send(trace.as_ref());
    answer
}

const fn ending(fail: &Fail) -> (Outcome, &'static str) {
    match fail {
        Fail::Bad(_) => (Outcome::Refused, "invalid_arguments"),
        Fail::Stop(Stop::Fail(Error::Failure(code))) => (Outcome::Refused, code),
        Fail::Stop(Stop::Library(_)) => (Outcome::Failed, "library_unavailable"),
        Fail::Stop(Stop::Fail(_) | Stop::Reply(_)) => (Outcome::Failed, "server_error"),
    }
}

pub(in super::super) async fn agent<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    call: &Call,
) -> Result<String, Stop> {
    let started = Instant::now();
    let answer = run(api, access, call).await;
    let (outcome, reason) = answer
        .as_ref()
        .err()
        .map(ending)
        .map_or((Outcome::Done, None), |(outcome, reason)| {
            (outcome, Some(Label::new(reason)))
        });
    send(AgentTool {
        reader: &access.principal,
        tool: Label::new(call.tool.name),
        outcome,
        reason,
        took: started.elapsed(),
    });
    told::<S>(answer)
}
