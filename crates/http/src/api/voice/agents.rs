use std::sync::{Arc, Mutex, PoisonError};

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{
    OwnerVoice, PluginPayer, SpeechVoice, VoiceAgentChange, VoiceAgentInfo, VoiceAgents, VoiceProblem,
};
use wordperch_core::language::Language;
use wordperch_intelligence_api::voice::purpose::Purpose;
use wordperch_intelligence_api::voice::session::Lost;
use wordperch_providers_api::accounts::Accounts as _;
use wordperch_reading_api::account::Account as _;
use wordperch_store::{Error, now};
use wordperch_voice_api::{
    About, Choices as _, Chosen, Connect as _, Consent, Obstacle, Payer, QUESTION_WAITING, Refusal, Saved, VoiceAgent,
};

use super::sample::Samples;
use super::{READER_COOKIE, chat, helper, private};
use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::{Call, Stop, ok, trusted, untrusted};
use crate::api::catalog;
use crate::api::support::{cookie, error, language, query};

type Agent = Arc<dyn VoiceAgent>;

pub(super) const SERVER: &str = "server";
const TALK: &str = "voice.talk";

#[derive(Debug, Default)]
pub(in crate::api) struct Held {
    server: Mutex<Option<(Saved, String, Agent)>>,
    pub(super) samples: Samples,
}

#[derive(Debug, Clone)]
pub(super) struct Found {
    pub(super) agent: Agent,
    pub(super) refusal: Option<Refusal>,
    pub(super) allowed: bool,
    pub(super) saves: bool,
}

#[derive(Debug)]
pub(super) struct Picked {
    pub(super) found: Found,
    pub(super) voice: Option<String>,
}

#[derive(Debug)]
pub(super) struct Listed {
    found: Vec<Found>,
    withheld: Vec<Found>,
    chosen: Option<Chosen>,
    first: Option<String>,
    off: bool,
}

impl Found {
    fn is(&self, id: &str) -> bool {
        self.agent.about().id == id
    }

    fn withheld(&self) -> bool {
        self.refusal
            .as_ref()
            .is_some_and(|refusal| matches!(refusal.obstacle, Obstacle::Off | Obstacle::NotForYou))
    }
}

impl Listed {
    fn picked(&self) -> Option<&Found> {
        let named = |id: &str| self.found.iter().find(|found| found.is(id));
        let ready = |found: &&Found| found.refusal.is_none();
        let own = self.chosen.as_ref().and_then(|chosen| named(&chosen.agent));
        let first = self.first.as_deref().and_then(named).filter(ready);
        own.or(first)
            .or_else(|| self.found.iter().find(ready))
            .or_else(|| self.found.first())
    }

    pub(super) const fn off(&self) -> bool {
        self.off
    }

    pub(super) fn pick(&self, asked: Option<&str>) -> Option<Picked> {
        let found = match asked {
            Some(id) => self.found.iter().find(|found| found.is(id)),
            None => self.picked(),
        }?;
        Some(Picked {
            voice: self.voice(found),
            found: found.clone(),
        })
    }

    fn voice(&self, found: &Found) -> Option<String> {
        let chosen = self.chosen.as_ref().filter(|chosen| found.is(&chosen.agent));
        let saved = chosen.and_then(|chosen| chosen.voice.as_deref());
        found.agent.abilities().voice(saved)
    }

    fn helped(&self) -> impl Iterator<Item = &str> {
        let helped = self
            .found
            .iter()
            .filter(|found| helper::answers_for(found.agent.abilities()));
        helped.map(|found| found.agent.about().id.as_str())
    }

    fn answered(&self, shown: &mut VoiceAgents, by: Option<&str>) {
        for id in self.helped() {
            for agent in shown.agents.iter_mut().filter(|agent| agent.id == id) {
                agent.answered_by = by.map(str::to_owned);
            }
        }
    }

    fn shown(&self, waiting: &[OwnerVoice], language: Language) -> VoiceAgents {
        let turn_on = |found: &Found| waiting.iter().find(|voice| found.is(&voice.id)).cloned();
        let hidden = self.withheld.iter().filter(|found| turn_on(found).is_some());
        let shown = self.found.iter().chain(hidden);
        VoiceAgents {
            chosen: self.picked().map(|found| found.agent.about().id.clone()),
            off: self.off,
            agents: shown
                .map(|found| VoiceAgentInfo {
                    turn_on: turn_on(found),
                    ..told(found, self.voice(found), language)
                })
                .collect(),
        }
    }
}

pub(super) fn purposes() -> Vec<String> {
    Purpose::ALL.map(|purpose| purpose.code().to_owned()).to_vec()
}

pub(super) fn named(about: &About, language: Language) -> String {
    if about.id == SERVER {
        language.pick(about.name.as_str(), "Voz de casa").to_owned()
    } else {
        about.name.clone()
    }
}

fn told(found: &Found, voice: Option<String>, language: Language) -> VoiceAgentInfo {
    let (about, abilities) = (found.agent.about(), found.agent.abilities());
    let voices = abilities.voices.iter().map(|voice| SpeechVoice {
        id: voice.id.clone(),
        name: voice.name.clone(),
        language: voice.language.clone(),
        description: voice.description.clone(),
    });
    VoiceAgentInfo {
        id: about.id.clone(),
        name: named(about, language),
        destination: about.destination.clone(),
        provider: about.supplier.clone(),
        account: about.connects.clone(),
        kept: about.kept.as_ref().map(|kept| kept.pick(language).to_owned()),
        paid_by: match about.payer {
            Payer::Nobody => PluginPayer::Nobody,
            Payer::Owner => PluginPayer::Owner,
            Payer::Reader => PluginPayer::Reader,
        },
        problem: found.refusal.as_ref().map(|refusal| match refusal.obstacle {
            Obstacle::Off => VoiceProblem::Off,
            Obstacle::NotForYou => VoiceProblem::NotForYou,
            Obstacle::SignedOut => VoiceProblem::SignedOut,
            Obstacle::Unavailable => VoiceProblem::Unavailable,
        }),
        reason: found.refusal.as_ref().map(|refusal| refusal.words.clone()),
        turn_on: None,
        answered_by: None,
        question: found
            .refusal
            .as_ref()
            .is_some_and(|refusal| refusal.code == QUESTION_WAITING),
        allowed: about.asks.then_some(found.allowed),
        saves: about.asks.then_some(found.saves),
        languages: abilities.languages.clone(),
        voice,
        voices: voices.collect(),
        samples: abilities.typed,
        typed: abilities.typed,
        interrupts: abilities.interrupts,
        actions: if abilities.hands_off || abilities.tools {
            wordperch_harness_api::ACTIONS.map(str::to_owned).to_vec()
        } else {
            abilities.actions.clone()
        },
        purposes: purposes(),
        speaks_first: Some(abilities.opens),
    }
}

pub(super) async fn reader<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    if cookie(&parts.headers, READER_COOKIE).is_none() {
        return Err(Stop::Reply(error(StatusCode::UNAUTHORIZED, "sign_in_required")));
    }
    crate::api::ai_accounts::reader(api, parts, false).await
}

pub(super) fn opened<S: Services>(api: &Api<S>, saved: &Saved) -> Option<String> {
    let sealed = saved.sealed_key.as_deref()?;
    let plain = api
        .installation_key()?
        .decrypt(sealed, wordperch_crypto::aad::VOICE_SERVICE_KEY)
        .ok()?;
    String::from_utf8(plain).ok()
}

pub(super) async fn server<S: Services>(api: &Arc<Api<S>>) -> Result<Option<Agent>, Stop> {
    let Some(saved) = api.db(|store| store.read(S::VoiceChoices::service)).await? else {
        return Ok(None);
    };
    let Some(format) = crate::api::plugins::voice_format(api).await else {
        return Ok(None);
    };
    let mut held = api.voice.server.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, _, agent)) = held
        .as_ref()
        .filter(|(known, version, _)| *known == saved && *version == format.version)
    {
        return Ok(Some(Arc::clone(agent)));
    }
    let key = opened(api, &saved);
    if saved.sealed_key.is_some() && key.is_none() {
        tracing::warn!("the live voice service's key could not be opened");
        return Ok(None);
    }
    *held = S::VoiceConnect::connect(&saved.service, key.as_deref(), &format)
        .inspect_err(|_| tracing::warn!("the saved live voice service could not be used"))
        .ok()
        .map(|agent| (saved, format.version.clone(), agent));
    Ok(held.as_ref().map(|(_, _, agent)| Arc::clone(agent)))
}

pub(super) fn lost<S: Services>(
    db: &rusqlite::Connection,
    session: &str,
    reader: &str,
    agent: &str,
) -> wordperch_store::Result<Option<Lost>> {
    let lost = crate::api::access::lost::<S>(db, session, reader)?;
    let gone = agent == SERVER && S::VoiceChoices::service(db)?.is_none();
    Ok(lost.or_else(|| gone.then_some(Lost::Voice)))
}

pub(super) async fn everyone<S: Services>(api: &Arc<Api<S>>, reader: Option<&str>) -> Result<Vec<Agent>, Stop> {
    let mut agents = crate::api::ai_accounts::accounts(api).await?.voices().await;
    agents.extend(server(api).await?);
    for plugin in crate::api::plugins::voices(api, reader).await? {
        if agents.iter().all(|agent| agent.about().id != plugin.id) && plugin.id != SERVER {
            agents.push(S::VoiceConnect::plugged(plugin));
        }
    }
    Ok(agents)
}

pub(super) async fn listed<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Listed, Stop> {
    let agents = everyone(api, Some(reader)).await?;
    let asked: Vec<(String, String, bool)> = agents
        .iter()
        .map(|agent| agent.about())
        .map(|about| (about.id.clone(), about.destination.clone(), about.asks))
        .collect();
    let who = reader.to_owned();
    let (agreed, chosen, first, off) = api
        .db(move |store| {
            store.read(|db| {
                let agreed = asked
                    .iter()
                    .map(|(id, to, asks)| {
                        Ok((
                            !asks || S::VoiceChoices::allowed(db, &who, id, to)?,
                            !asks || S::VoiceChoices::saves(db, &who, id, to)?,
                        ))
                    })
                    .collect::<wordperch_store::Result<Vec<(bool, bool)>>>()?;
                let settings = S::ReadingAccount::preferences(db, &who)?;
                let off = settings.values.get(TALK).is_some_and(|value| value == "off");
                Ok((
                    agreed,
                    S::VoiceChoices::chosen(db, &who)?,
                    S::VoiceChoices::first(db)?,
                    off,
                ))
            })
        })
        .await?;
    let mut found = Vec::new();
    for (agent, (allowed, saves)) in agents.into_iter().zip(agreed) {
        found.push(Found {
            refusal: agent.refusal(reader).await,
            agent,
            allowed,
            saves,
        });
    }
    let mut withheld = Vec::new();
    if found.iter().any(|one| !one.withheld()) {
        let kept = |one: &Found| !one.withheld() || chosen.as_ref().is_some_and(|chosen| one.is(&chosen.agent));
        (found, withheld) = found.into_iter().partition(kept);
    }
    Ok(Listed {
        found,
        withheld,
        chosen,
        first,
        off,
    })
}

async fn answered_by<S: Services>(api: &Arc<Api<S>>, parts: &Parts, reader: &str) -> Option<String> {
    let token = cookie(&parts.headers, READER_COOKIE).map(|token| Token::of(parts, token.to_owned()))?;
    let picks = chat::picks(api, reader, query(&parts.uri, "thread")).await.ok()?;
    let reader = catalog::reader(api, Some(token), false).await.ok()?;
    let (_, name) = helper::answering(api, &reader, None, picks).await?;
    Some(name).filter(|name| !name.is_empty())
}

async fn shown<S: Services>(api: &Arc<Api<S>>, parts: &Parts, reader: &str) -> Result<Response, Stop> {
    let waiting = private::waiting(api, parts, reader).await?;
    let listed = listed(api, reader).await?;
    let mut shown = listed.shown(&waiting, language(parts));
    if listed.helped().next().is_some() {
        listed.answered(&mut shown, answered_by(api, parts, reader).await.as_deref());
    }
    Ok(ok(&shown))
}

pub(super) async fn agents<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = reader(api, parts).await?;
    shown(api, parts, &reader).await
}

pub(super) async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = reader(api, &call.parts).await?;
    let change: VoiceAgentChange = call.json(2048, "invalid_voice_request").await?;
    if change.allowed {
        agreed(&listed(api, &reader).await?, &id, &change)?;
    }
    let who = reader.clone();
    api.db(move |store| {
        store.write(|tx| {
            if !change.allowed {
                return S::VoiceChoices::withdraw(tx, &who, &id);
            }
            let given = Consent {
                principal: &who,
                agent: &id,
                destination: &change.destination,
                saves: change.saves,
            };
            S::VoiceChoices::allow(tx, &given, now())?;
            if change.chosen {
                let chosen = Chosen {
                    agent: id,
                    voice: change.voice,
                };
                S::VoiceChoices::choose(tx, &who, &chosen, now())?;
            }
            Ok(())
        })
    })
    .await?;
    shown(api, &call.parts, &reader).await
}

fn agreed(listed: &Listed, id: &str, change: &VoiceAgentChange) -> Result<(), Stop> {
    let found = listed.found.iter().find(|found| found.is(id));
    let agent = &found.ok_or(Stop::Fail(Error::Failure("voice_agent_not_found")))?.agent;
    if agent.about().destination != change.destination {
        return Err(Stop::Fail(Error::Failure("voice_destination_changed")));
    }
    let voices = &agent.abilities().voices;
    let known = |voice: &String| voices.iter().any(|known| known.id == *voice);
    if change.voice.as_ref().is_some_and(|voice| !known(voice)) {
        return Err(Stop::Fail(Error::Failure("invalid_voice_request")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ready::tests::found;
    use super::*;

    fn refused(obstacle: Obstacle, code: &'static str) -> Refusal {
        Refusal {
            obstacle,
            code,
            words: "Not now.".into(),
        }
    }

    fn waiting(id: &str) -> OwnerVoice {
        OwnerVoice {
            id: id.into(),
            name: "Far voice".into(),
            provider: "Example".into(),
            reason: "Only one person may use it.".into(),
            points: vec!["Your voice goes to Example.".into()],
            version: "v1".into(),
            on: false,
            yours: false,
        }
    }

    #[test]
    fn a_voice_that_is_off_is_listed_only_for_the_owner_who_can_turn_it_on() {
        let listed = Listed {
            found: vec![found("near", None).0],
            withheld: vec![found("far", Some(refused(Obstacle::Off, "off"))).0],
            chosen: None,
            first: None,
            off: false,
        };
        let ids = |shown: &VoiceAgents| shown.agents.iter().map(|agent| agent.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&listed.shown(&[], Language::English)), ["near"]);
        assert_eq!(ids(&listed.shown(&[waiting("other")], Language::English)), ["near"]);
        let shown = listed.shown(&[waiting("far")], Language::English);
        assert_eq!(ids(&shown), ["near", "far"]);
        assert_eq!(shown.chosen.as_deref(), Some("near"));
        let [near, far] = shown.agents.as_slice() else {
            panic!("{shown:?}")
        };
        assert_eq!((near.problem, near.turn_on.as_ref()), (None, None));
        assert_eq!(
            (far.problem, far.turn_on.as_ref()),
            (Some(VoiceProblem::Off), Some(&waiting("far")))
        );
        assert!(listed.pick(Some("far")).is_none(), "it can't be talked to yet");
    }

    #[test]
    fn a_running_call_is_lost_once_the_owners_voice_service_is_disconnected() {
        use crate::api::ai::space::tests::world::{ANN, World, cookie_of};
        type Choices = <crate::Tested as Services>::VoiceChoices;
        let world = World::new();
        let calling = |session: &str, agent: &str| lost::<crate::Tested>(&world.db, session, ANN, agent).unwrap();
        let signed_in = cookie_of(ANN);
        let service = wordperch_voice_api::Service {
            address: "ws://10.0.0.9/v1".into(),
            ..wordperch_voice_api::Service::default()
        };
        Choices::save(&world.db, &service, wordperch_voice_api::KeyChange::Keep, 5).unwrap();
        assert_eq!(calling(&signed_in, SERVER), None);
        Choices::forget(&world.db).unwrap();
        assert_eq!(calling(&signed_in, SERVER), Some(Lost::Voice));
        assert_eq!(
            calling(&signed_in, "another-voice"),
            None,
            "every other voice looks for itself"
        );
        assert_eq!(calling("nobody", SERVER), Some(Lost::SignIn));
    }

    #[test]
    fn only_a_voice_that_leaves_questions_to_an_account_names_it() {
        let listed = Listed {
            found: vec![found("near", None).0, found("helped", None).0],
            withheld: Vec::new(),
            chosen: None,
            first: None,
            off: false,
        };
        assert_eq!(listed.helped().collect::<Vec<_>>(), ["helped"]);
        let mut shown = listed.shown(&[], Language::English);
        listed.answered(&mut shown, Some("Lantern"));
        let named = |shown: &VoiceAgents| {
            let names = shown.agents.iter().map(|agent| agent.answered_by.clone());
            names.collect::<Vec<_>>()
        };
        assert_eq!(named(&shown), [None, Some("Lantern".to_owned())]);
        listed.answered(&mut shown, None);
        assert_eq!(named(&shown), [None, None], "no account answers");
    }

    #[test]
    fn every_voice_takes_a_purpose_and_says_whether_it_speaks_first() {
        for (id, first) in [("opens-first", true), ("near", false)] {
            let (voice, _) = found(id, None);
            let told = told(&voice, None, Language::English);
            assert_eq!((told.purposes, told.speaks_first), (purposes(), Some(first)));
        }
        assert_eq!(purposes(), ["catchUp", "remember"]);
    }

    #[test]
    fn a_providers_question_is_told_apart_from_a_missing_sign_in() {
        let question = |code| {
            told(
                &found("far", Some(refused(Obstacle::SignedOut, code))).0,
                None,
                Language::English,
            )
            .question
        };
        assert!(question(QUESTION_WAITING));
        assert!(!question("signed_out"));
        assert!(!told(&found("near", None).0, None, Language::English).question);
    }

    #[test]
    fn the_owners_own_voice_service_is_named_in_the_readers_language() {
        let mut about = found("near", None).0.agent.about().clone();
        assert_eq!(named(&about, Language::Spanish), about.name);
        about.id = SERVER.to_owned();
        assert_eq!(named(&about, Language::English), about.name);
        assert_eq!(named(&about, Language::Spanish), "Voz de casa");
    }
}
