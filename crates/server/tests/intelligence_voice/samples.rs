use std::sync::Arc;

use wordperch_intelligence::voice::{self, Sample};
use wordperch_intelligence_api::voice::session::Unheard;
use wordperch_server::Domains;
use wordperch_testkit::voice::{KEY, VoiceServer};
use wordperch_voice_api::VoiceAgent;

use crate::agents::{endpoint, linked};
use crate::world::{World, world};

fn asking(world: &World, agent: Arc<dyn VoiceAgent>, voice: Option<&str>) -> Sample {
    Sample {
        tasks: Arc::clone(&world.tasks),
        agent,
        reader: "ann".into(),
        voice: voice.map(str::to_owned),
        language: "es".into(),
    }
}

async fn heard(sample: Sample) -> Result<Vec<u8>, Unheard> {
    let mut told = None;
    voice::sample::<Domains>(sample, |sound| told = Some(sound)).await;
    told.unwrap()
}

#[tokio::test]
async fn a_sample_is_spoken_in_the_asked_voice_without_a_book() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    let sound = heard(asking(&world, agent, Some("bass"))).await.unwrap();
    assert!(!sound.is_empty() && sound.len().is_multiple_of(2));
    let sent = server.heard();
    let told = sent.iter().map(ToString::to_string).collect::<String>();
    assert!(told.contains("bass") && told.contains("in Spanish"), "{told}");
    assert!(!told.contains("Lighthouse"), "{told}");
}

#[tokio::test]
async fn codex_always_starts_with_one_of_its_voices() {
    let (world, _gone) = linked().await;
    let agent: Arc<dyn VoiceAgent> = Arc::new(world.provider.voice().await.in_band());
    let voices = &agent.abilities().voices;
    assert!(voices.len() > 20 && voices.iter().any(|voice| voice.description.is_some()));
    let first = voices[0].id.as_str();
    assert_ne!(first, "cove");
    for (voice, wanted) in [(Some("cove"), "cove"), (None, first), (Some("nobody"), first)] {
        heard(asking(&world, Arc::clone(&agent), voice)).await.unwrap();
        let started = world.engine.created();
        let mut commands = started.iter().map(|container| container["Cmd"].to_string());
        let command = commands.rfind(|command| command.contains("app-server")).unwrap();
        let set = format!("realtime.voice=\\\"{wanted}\\\"");
        assert!(command.contains(&set), "{command}");
    }
}

#[tokio::test]
async fn a_reader_over_their_limit_hears_no_new_sample() {
    let world = world().await;
    let server = VoiceServer::realtime().await.unwrap();
    let agent = endpoint(&server, Some(KEY)).await;
    world
        .store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO reader_permission(principal_id, daily_requests, updated_at) VALUES('ann', 1, 0);
                 INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at)
                    VALUES('ann', 'one', 'b1', 'voice', 'm', 'd', 'completed', unixepoch());",
            )?;
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
    let refused = heard(asking(&world, agent, None)).await;
    assert_eq!(refused, Err(Unheard::Limit("intelligence_limit_daily")));
    assert_eq!(server.asked(), Vec::<String>::new());
}
