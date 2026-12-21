use std::time::Duration;

use wordperch_plugin::service::{self, Message, ServiceError};
use wordperch_plugin::{Access, Contributions, Plugin, Request, Response, Router, http, settings};

const LIMIT: usize = 1024 * 1024;
const SOON: Duration = Duration::from_secs(5);

#[derive(Default)]
struct ServiceLab;

fn named(error: ServiceError) -> String {
    match error {
        ServiceError::Refused(reason) => format!("refused: {reason}"),
        ServiceError::KeyRejected => "key rejected".into(),
        ServiceError::Failed(reason) => format!("failed: {reason}"),
        ServiceError::Timeout => "timeout".into(),
    }
}

fn fetched(path: &str) -> String {
    let read = service::get(path).and_then(|mut incoming| {
        let status = incoming.answer().status;
        let body = incoming.all(LIMIT)?;
        Ok(format!("{status} {}", String::from_utf8_lossy(&body)))
    });
    read.unwrap_or_else(named)
}

fn talk() -> Result<String, ServiceError> {
    let mut session = service::connect("live")?;
    session.send(&Message::Text("hello".into()))?;
    let answer = session.receive(SOON)?;
    let quiet = session.receive(Duration::from_millis(50));
    session.send(&Message::Text("bye".into()))?;
    let ended = session.receive(SOON)?;
    Ok(format!("{answer:?}; {quiet:?}; {ended:?}"))
}

fn crowd() -> Result<usize, ServiceError> {
    let mut held = Vec::new();
    loop {
        match service::get("v1/open") {
            Ok(incoming) => held.push(incoming),
            Err(ServiceError::Refused(_)) => return Ok(held.len()),
            Err(error) => return Err(error),
        }
    }
}

impl ServiceLab {
    fn routes() -> Router<Self> {
        Router::new()
            .get("fetch", Access::Reader, |_, request| {
                Ok(Response::ok(&fetched(request.query_value("path").unwrap_or_default())))
            })
            .get("talk", Access::Reader, |_, _| {
                Ok(Response::ok(&talk().unwrap_or_else(named)))
            })
            .get("crowd", Access::Reader, |_, _| {
                Ok(Response::ok(&crowd().map_err(named)?))
            })
            .get("settings", Access::Reader, |_, _| {
                let keys = ["service.address", "service.key", "service.certificate"];
                Ok(Response::ok(&keys.map(settings::get)))
            })
            .get("around", Access::Reader, |_, _| {
                Ok(Response::ok(&http::get("https://service/", &[]).is_ok()))
            })
    }
}

impl Plugin for ServiceLab {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default().routes(&Self::routes()))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }
}

wordperch_plugin::export!(ServiceLab);

#[cfg(test)]
mod tests {
    use wordperch_plugin::service::Message;
    use wordperch_plugin::test_host::{ServiceAnswer, ServiceSent, ServiceSession, TestHost};
    use wordperch_plugin::{Caller, Method};

    use super::ServiceLab;

    fn body(host: &TestHost<ServiceLab>, path: &str) -> String {
        let answer = host.call(&Caller::reader("r1"), Method::Get, path).unwrap();
        answer.body.unwrap()
    }

    #[test]
    fn the_test_host_answers_as_the_server_does() {
        let host = TestHost::<ServiceLab>::new(include_str!("../plugin.json"))
            .with_service_answer(ServiceAnswer::get("v1/a", 200, "text/plain", &[b"o", b"k"]))
            .with_service_session(ServiceSession::new("live", vec![Message::Text("hi".into())]));
        assert_eq!(body(&host, "fetch?path=v1/a"), r#""200 ok""#);
        assert_eq!(
            body(&host, "fetch?path=admin"),
            r#""refused: The plugin's manifest does not list the path 'admin'.""#
        );
        assert!(body(&host, "talk").contains("hi"));
        assert_eq!(host.service_sent().last(), Some(&ServiceSent::Closed));
    }
}
