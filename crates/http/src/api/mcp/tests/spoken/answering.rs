use std::sync::atomic::AtomicBool;

use wordperch_intelligence_api::voice::session::Question;
use wordperch_providers_api::task::Aloud;

use super::super::private_books::library;
use super::remembering::put;
use super::*;
use crate::api::ai::space::tests::script::say;
use crate::api::ai::space::tests::world::{ANN, World as Space};
use crate::api::catalog;
use crate::api::voice::chat::picks;
use crate::api::voice::helper::{About as Asking, answering, helper};

async fn named(world: &Space, thread: Option<&str>) -> String {
    let token = Some("A".repeat(43).into());
    let reader = catalog::reader(&world.api, token, false).await.ok().unwrap();
    let picks = Box::pin(picks(&world.api, ANN, thread.map(str::to_owned)))
        .await
        .ok()
        .unwrap();
    Box::pin(answering(&world.api, &reader, None, picks)).await.unwrap().1
}

#[tokio::test]
async fn the_account_named_before_a_call_is_the_one_that_answers_in_it() {
    let world = library();
    let small = world.chat(ANN).await;
    let answer = || vec![say(&["Mara is the keeper."])];
    world.ask_model("small", ANN, &small, "Who is Mara?", answer()).await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    let large = world.chat(ANN).await;
    world.ask_model("large", ANN, &large, "Who is Mara?", answer()).await;

    assert_eq!(Box::pin(named(&world, None)).await, "large", "the last one used");
    for (thread, account) in [(&small, "small"), (&large, "large")] {
        assert_eq!(Box::pin(named(&world, Some(thread))).await, account);
        let about = Asking {
            book: None,
            thread: Some(thread.clone()),
            saves: false,
        };
        let picks = Box::pin(picks(&world.api, ANN, Some(thread.clone())))
            .await
            .ok()
            .unwrap();
        let desk = Box::pin(helper(&world.api, &"A".repeat(43).into(), about, picks, &[]))
            .await
            .unwrap();
        let asked = format!("SELECT count(*) FROM ai_task WHERE provider->>'$.id'='account:{account}'");
        let before = world.count(&asked);
        world
            .script
            .steps
            .lock()
            .unwrap()
            .push_back(say(&["Mara keeps the light."]));
        let answer = desk.ask(Question {
            id: wordperch_store::uuid().unwrap(),
            text: "Who is Mara?".to_owned(),
            aloud: Aloud {
                guide: "Answer aloud.".into(),
                tools: put(&world, thread, &format!("spoken-{account}"), "Who is Mara?"),
            },
            over: Arc::new(AtomicBool::new(false)),
        });
        assert_eq!(answer.await.unwrap(), "Mara keeps the light.");
        assert_eq!(world.count(&asked), before + 1, "{account} was asked");
    }
}
