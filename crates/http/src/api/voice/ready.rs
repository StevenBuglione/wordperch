use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;

use super::agents::{self, Found};
use super::refusal;
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, no_content, trusted, untrusted};

pub(super) async fn ready<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = agents::reader(api, parts).await?;
    let listed = agents::listed(api, &reader).await?;
    if let Some(picked) = listed.pick(None) {
        stand_by(&picked.found, listed.off(), &reader);
    }
    Ok(no_content())
}

fn stand_by(found: &Found, off: bool, reader: &str) {
    if !off && refusal(found, false).is_none() {
        found.agent.stand_by(reader);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Mutex;

    use wordperch_harness_api::Conversation;
    use wordperch_voice_api::{Abilities, About, Behind, Codes, Obstacle, Opened, Payer, Pending, Refusal, VoiceAgent};

    use super::*;

    #[derive(Debug)]
    pub(in crate::api::voice) struct Voice(About, Abilities, Mutex<Vec<String>>);

    impl VoiceAgent for Voice {
        fn about(&self) -> &About {
            &self.0
        }

        fn abilities(&self) -> &Abilities {
            &self.1
        }

        fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
            Box::pin(async { None })
        }

        fn stand_by(&self, reader: &str) {
            self.2.lock().unwrap().push(reader.to_owned());
        }

        fn open<'a>(&'a self, _: &'a str, _: Conversation, _: Option<Behind>) -> Pending<'a, Opened> {
            Box::pin(async { panic!("nothing opens here") })
        }
    }

    pub(in crate::api::voice) fn found(id: &str, refusal: Option<Refusal>) -> (Found, Arc<Voice>) {
        let named = || id.to_owned();
        let about = About {
            id: named(),
            name: named(),
            label: named(),
            monogram: named(),
            destination: named(),
            supplier: None,
            connects: None,
            kept: None,
            payer: Payer::Reader,
            asks: true,
            route: named(),
            provider: named(),
            account: None,
            sign_in: None,
            codes: Codes::default(),
        };
        let abilities = Abilities {
            opens: id.starts_with("opens"),
            functions: id == "helped",
            ..Abilities::default()
        };
        let voice = Arc::new(Voice(about, abilities, Mutex::default()));
        let found = Found {
            agent: Arc::<Voice>::clone(&voice),
            refusal,
            allowed: true,
            saves: false,
        };
        (found, voice)
    }

    fn told(refusal: Option<Obstacle>, allowed: bool, off: bool) -> Vec<String> {
        let refusal = refusal.map(|obstacle| Refusal {
            obstacle,
            code: "refused",
            words: "simulated".to_owned(),
        });
        let (found, voice) = found("simulated", refusal);
        let found = Found { allowed, ..found };
        stand_by(&found, off, "ann");
        voice.2.lock().unwrap().clone()
    }

    #[test]
    fn only_a_reader_who_may_call_right_now_has_a_call_made_ready() {
        assert_eq!(told(None, true, false), ["ann"]);
        assert!(told(None, true, true).is_empty(), "Talk is off");
        assert!(told(None, false, false).is_empty(), "they never agreed");
        for obstacle in [
            Obstacle::Off,
            Obstacle::NotForYou,
            Obstacle::SignedOut,
            Obstacle::Unavailable,
        ] {
            assert!(told(Some(obstacle), true, false).is_empty(), "{obstacle:?}");
        }
    }
}
