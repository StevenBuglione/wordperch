use serde_json::json;
use wordperch_plugin::{
    Access, Contributions, Plugin, Request, Response, Router, ViewAction, ViewNode, ViewRequest, ViewSlot, clock,
    storage,
};

#[derive(Default)]
struct Greeter;

impl Greeter {
    fn routes() -> Router<Self> {
        Router::new()
            .get("hello/{name}", Access::Reader, |_, request| {
                let calls = count("calls")?;
                Ok(Response::ok(&json!({
                    "greeting": format!("Hello, {}", request.param("name").unwrap_or_default()),
                    "version": 1,
                    "calls": calls,
                })))
            })
            .get("slow", Access::Reader, |_, _| {
                let until = clock::now_seconds() + 2;
                while clock::now_seconds() < until {}
                Ok(Response::ok("finished by version 1"))
            })
    }
}

fn count(key: &str) -> Result<i64, String> {
    let next = match storage::get(key) {
        Some(stored) => stored.parse::<i32>().map_err(|e| format!("{e}"))? + 1,
        None => 1,
    };
    storage::put(key, &next.to_string())?;
    Ok(i64::from(next))
}

impl Plugin for Greeter {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default()
            .routes(&Self::routes())
            .view("greeting", ViewSlot::Home, Access::Reader, &[])
            .schedule("tick", 1))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }

    fn render(&self, view: &str, _: ViewRequest) -> Result<Option<ViewNode>, String> {
        Ok((view == "greeting").then(|| ViewNode::section("Greeter", vec![ViewNode::text("Hello from version 1")])))
    }

    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        self.render(view, action.request)
    }

    fn tick(&self, schedule: &str) -> Result<(), String> {
        if schedule == "tick" {
            count("ticks")?;
        }
        Ok(())
    }
}

wordperch_plugin::export!(Greeter);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{Caller, Method, ViewRequest};

    use super::Greeter;

    fn host() -> TestHost<Greeter> {
        TestHost::new(include_str!("../plugin.json"))
    }

    #[test]
    fn it_greets_in_english_and_counts_calls_in_storage() {
        let host = host();
        for calls in 1..=2 {
            let answer = host.call(&Caller::reader("r1"), Method::Get, "hello/Ada").unwrap();
            let expected = format!(r#"{{"greeting":"Hello, Ada","version":1,"calls":{calls}}}"#);
            assert_eq!((answer.status, answer.body.as_deref()), (200, Some(expected.as_str())));
        }
        assert_eq!(host.storage()["calls"], "2");
    }

    #[test]
    fn its_view_and_schedule_are_the_jars() {
        let host = host();
        let view = host
            .render("greeting", ViewRequest::new(Caller::owner()))
            .unwrap()
            .unwrap();
        assert_eq!(
            view.to_json(),
            r#"{"type":"section","title":"Greeter","children":[{"type":"text","text":"Hello from version 1","style":"BODY"}],"footnote":null}"#
        );
        assert_eq!(host.problems("greeting", &view), Vec::<String>::new());
        host.tick("tick").unwrap();
        host.tick("tick").unwrap();
        assert_eq!(host.storage()["ticks"], "2");
        let contributions = host.start().unwrap();
        assert_eq!(
            (
                contributions.schedules[0].name.as_str(),
                contributions.schedules[0].every_seconds
            ),
            ("tick", 1)
        );
    }
}
