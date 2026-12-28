use axum::http::StatusCode;
use axum::response::Response;
use wordperch_contract::types::PluginProblem;
use wordperch_core::language::Language;
use wordperch_plugins_api::words;

use crate::api::account::Stop;
use crate::api::support::private_json;

pub(in crate::api) fn refusal(status: StatusCode, code: &str, detail: &str) -> Response {
    let problem = PluginProblem {
        code: code.to_owned(),
        detail: detail.to_owned(),
    };
    let mut reply = private_json(status, &problem);
    reply.extensions_mut().insert(problem);
    reply
}

fn told(reply: Response, language: Language) -> Response {
    match reply.extensions().get::<PluginProblem>() {
        Some(problem) => refusal(reply.status(), &problem.code, &said(&problem.detail, language)),
        None => reply,
    }
}

pub(in crate::api) fn said_in(result: Result<Response, Stop>, language: Language) -> Result<Response, Stop> {
    match result {
        Ok(reply) => Ok(told(reply, language)),
        Err(Stop::Reply(reply)) => Err(Stop::Reply(told(reply, language))),
        Err(other) => Err(other),
    }
}

fn said(detail: &str, language: Language) -> String {
    let detail = wordperch_agents::words::said(detail, language);
    words::said(&detail, language)
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;

    use super::*;

    async fn read(result: Result<Response, Stop>) -> (u16, String) {
        let (Ok(reply) | Err(Stop::Reply(reply))) = result else {
            panic!("no reply");
        };
        let status = reply.status().as_u16();
        let bytes = to_bytes(reply.into_body(), 4096).await.unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn a_refusal_keeps_its_code_and_is_said_in_the_readers_language() {
        let refused = || {
            Err(Stop::Reply(refusal(
                StatusCode::CONFLICT,
                "registry_exists",
                "That registry is already added.",
            )))
        };
        let (status, english) = read(said_in(refused(), Language::English)).await;
        assert_eq!(status, 409);
        assert!(english.contains("That registry is already added."), "{english}");
        let (status, spanish) = read(said_in(refused(), Language::Spanish)).await;
        assert_eq!(status, 409);
        assert!(spanish.contains("registry_exists"), "{spanish}");
        assert!(spanish.contains("Ese registro ya está añadido."), "{spanish}");
    }
}
