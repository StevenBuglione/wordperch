use std::sync::Arc;
use std::time::Duration;

use wordperch_core::told::Told;
use wordperch_harness_api::{Conversation, Failure, Input, Output, Problem, VoiceName};
use wordperch_net::service::{Entered, Message, Service, ServiceError, Session};
use wordperch_voice_api::{
    Abilities, About, Behind, Codes, Connect, Dial, Line, Opened, Payer, Pending, Plugged, Refusal, Service as Chosen,
    Talking, VoiceAgent, VoiceFormat,
};

use crate::Providers;
use crate::harness::Talk;

pub const SERVER: &str = "server";
const UNNAMED: &str = "Home voice";
const REPLY: Duration = Duration::from_secs(30);
const MONOGRAM: &str = "V";

#[derive(Debug)]
struct Remote {
    about: About,
    abilities: Abilities,
    format: VoiceFormat,
    dial: Arc<dyn Dial>,
}

#[derive(Debug)]
struct Live(Talk);

#[derive(Debug)]
struct Entrance {
    service: Service,
    path: String,
}

#[derive(Debug)]
struct Open(Session);

fn lost(error: &ServiceError) -> Failure {
    let problem = match error {
        ServiceError::KeyRejected => Problem::Account,
        ServiceError::Failed(_) | ServiceError::Timeout => Problem::Unavailable,
        ServiceError::Refused(_) => Problem::Failed,
    };
    Failure::new(problem, error.to_string())
}

impl Dial for Entrance {
    fn dial(&self) -> Pending<'_, Result<Box<dyn Line>, Failure>> {
        Box::pin(async move {
            let session = self.service.connect(&self.path).await.map_err(|error| lost(&error))?;
            let line: Box<dyn Line> = Box::new(Open(session));
            Ok(line)
        })
    }
}

impl Line for Open {
    fn send(&mut self, message: String) -> Pending<'_, Result<(), Failure>> {
        Box::pin(async move {
            let sent = self.0.send(Message::Text(message)).await;
            sent.map_err(|error| lost(&error))
        })
    }

    fn receive(&mut self) -> Pending<'_, Result<Option<String>, Failure>> {
        Box::pin(async move {
            match self.0.next().await.map_err(|error| lost(&error))? {
                Some(Message::Text(text)) => Ok(Some(text)),
                Some(Message::Binary(_)) => Err(Failure::new(Problem::Failed, "sent a message that isn't text")),
                None => Ok(None),
            }
        })
    }
}

impl VoiceAgent for Remote {
    fn about(&self) -> &About {
        &self.about
    }

    fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(std::future::ready(None))
    }

    fn open<'a>(&'a self, _: &'a str, talk: Conversation, _: Option<Behind>) -> Pending<'a, Opened> {
        Box::pin(async move {
            let talk = Talk::over(&self.format, self.dial.dial(), talk, REPLY).await?;
            let live: Box<dyn Talking> = Box::new(Live(talk));
            Ok(live)
        })
    }
}

impl Talking for Live {
    fn say(&mut self, input: Input) -> Pending<'_, ()> {
        Box::pin(self.0.say(input))
    }

    fn heard(&mut self) -> Pending<'_, Option<Output>> {
        Box::pin(self.0.heard())
    }

    fn close(self: Box<Self>) -> Pending<'static, ()> {
        Box::pin(self.0.close())
    }
}

fn about(id: &str, name: String, destination: String, kept: Option<String>, payer: Payer) -> About {
    About {
        id: id.to_owned(),
        label: name.clone(),
        name,
        monogram: MONOGRAM.to_owned(),
        route: destination.clone(),
        destination,
        supplier: None,
        connects: None,
        kept: kept.map(Told::from),
        payer,
        asks: true,
        provider: format!("voice:{id}"),
        account: None,
        sign_in: None,
        codes: Codes::default(),
    }
}

impl Connect for Providers {
    fn connect(chosen: &Chosen, key: Option<&str>, format: &VoiceFormat) -> Result<Arc<dyn VoiceAgent>, String> {
        let service = Service::new(&Entered {
            address: &chosen.address,
            key,
            ca: chosen.certificate.as_deref(),
            ..Entered::default()
        })
        .map_err(|error| error.to_string())?;
        let mut abilities = Abilities::from(&format.spec);
        if !chosen.voices.is_empty() {
            let named = |id: &String| VoiceName {
                id: id.clone(),
                name: id.clone(),
                language: None,
                description: None,
            };
            abilities.voices = chosen.voices.iter().map(named).collect();
        }
        let payer = if key.is_some() { Payer::Owner } else { Payer::Nobody };
        Ok(Arc::new(Remote {
            about: about(SERVER, UNNAMED.to_owned(), service.host(), None, payer),
            abilities,
            format: format.clone(),
            dial: Arc::new(Entrance {
                path: format.spec.asked(Some(&chosen.model)),
                service,
            }),
        }))
    }

    fn plugged(plugin: Plugged) -> Arc<dyn VoiceAgent> {
        let told = about(&plugin.id, plugin.name, plugin.destination, plugin.kept, plugin.payer);
        Arc::new(Remote {
            about: About {
                supplier: plugin.supplier,
                ..told
            },
            abilities: Abilities::from(&plugin.format.spec),
            format: plugin.format,
            dial: plugin.dial,
        })
    }
}
