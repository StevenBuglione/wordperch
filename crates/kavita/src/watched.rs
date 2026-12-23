use std::time::Instant;

use wordperch_signals::event::{Library, Outcome};
use wordperch_signals::{Label, send};

pub(crate) trait Watched {
    async fn asked(self, action: &'static str) -> reqwest::Result<reqwest::Response>;
}

impl Watched for reqwest::RequestBuilder {
    async fn asked(self, action: &'static str) -> reqwest::Result<reqwest::Response> {
        let started = Instant::now();
        let answer = self.send().await;
        let outcome = match &answer {
            Ok(reply) if reply.status().is_server_error() => Outcome::Failed,
            Ok(reply) if reply.status().is_client_error() => Outcome::Refused,
            Ok(_) => Outcome::Done,
            Err(_) => Outcome::Failed,
        };
        send(Library {
            action: Label::new(action),
            outcome,
            took: started.elapsed(),
        });
        answer
    }
}
