use std::sync::Arc;
use std::time::Instant;

use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::Call;
use wordperch_mcp_api::turn::TurnGrant;
use wordperch_signals::event::{Outcome, Tool};
use wordperch_signals::{Label, Trace, turn};

use super::super::super::Api;
use super::turn::turn as answered;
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
