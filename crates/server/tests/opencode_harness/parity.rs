use super::super::support::router::PAID;
use crate::*;
use wordperch_providers::{Failure, TaskResult};

fn asking(world: &World, model: &str, retention: Retention) -> OpenCodeProvider {
    let free = retention == Retention::FreeSample;
    let limit = Decimal::parse("0.01").unwrap();
    let route = RouterRoute::new(model, ANY, limit, retention).unwrap();
    let openrouter = OpenRouter::new(Arc::<Keys>::clone(&world.keys), route, &world.stand_in.base, free)
        .reconciliation(Reconciliation {
            reads: 1,
            pause: Duration::from_millis(20),
        });
    OpenCodeProvider::new(openrouter, world.hosting.clone(), Arc::clone(&world.relay), None).seconds(10)
}

fn scripted(world: &World, model: &str, record: &Value) {
    let chosen = format!("wordperch/{model}");
    world
        .engine
        .script(&id(RELAY), relay(&[completion(&generation(), 200)]));
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&chosen], &chosen), &answer()));
    world.stand_in.queue("/generation", 200, record);
}

fn pinned_by_the_relay(world: &World) -> Value {
    let created = world.engine.created();
    let command = created.first().unwrap()["Cmd"].as_array().unwrap();
    let after = command.iter().skip_while(|word| *word != "-body").nth(1);
    serde_json::from_str(after.unwrap().as_str().unwrap()).unwrap()
}

#[tokio::test]
async fn every_routing_rule_of_the_direct_route_reaches_the_relay() {
    for (model, retention, private) in [
        (MODEL, Retention::FreeSample, json!({"data_collection": "allow"})),
        (
            PAID,
            Retention::ZeroData,
            json!({"data_collection": "deny", "zdr": true}),
        ),
    ] {
        let world = world().await;
        scripted(&world, model, &router::record(&generation(), model, 120, 30, "0"));
        asking(&world, model, retention).run(explain()).await.unwrap();
        let body = pinned_by_the_relay(&world);
        let mut provider = body["provider"].as_object().unwrap().clone();
        let price = provider.remove("max_price").unwrap();
        assert_eq!(price["request"], json!(0), "{model}");
        assert_eq!(price["prompt"] == json!(0), model == MODEL, "{model}: {price}");
        let mut expected = json!({"only": ["synthetic"], "allow_fallbacks": false, "require_parameters": true});
        expected
            .as_object_mut()
            .unwrap()
            .extend(private.as_object().unwrap().clone());
        assert_eq!(Value::Object(provider), expected, "{model}");
    }
}

async fn recorded_as(world: &World, field: &str, value: Value) -> Result<TaskResult, Failure> {
    let mut record = router::record(&generation(), MODEL, 120, 30, "0");
    let data = record.pointer_mut("/data").unwrap().as_object_mut().unwrap();
    data.insert(field.into(), value);
    scripted(world, MODEL, &record);
    asking(world, MODEL, Retention::FreeSample).run(explain()).await
}

#[tokio::test]
async fn an_answer_whose_record_says_anything_else_has_an_unknown_outcome() {
    let world = world().await;
    recorded_as(&world, "cancelled", json!(false)).await.unwrap();
    for (field, value) in [
        ("model", json!("synthetic/other")),
        ("provider_name", json!("Another")),
        ("native_tokens_prompt", json!(121)),
        ("native_tokens_completion", json!(31)),
        ("total_cost", json!(0.001)),
        ("cancelled", json!(true)),
        ("is_byok", json!(true)),
        ("finish_reason", json!("length")),
    ] {
        let failure = recorded_as(&world, field, value).await.unwrap_err();
        assert_eq!(failure.problem, Problem::OutcomeUnknown, "{field}");
        assert!(failure.detail.unwrap().contains("doesn't match its reply"), "{field}");
    }
}

#[tokio::test]
async fn a_key_without_room_for_the_answer_starts_nothing() {
    for (remaining, starts) in [("0.5", true), ("0.0000001", false), ("0", false)] {
        let world = world().await;
        scripted(&world, PAID, &router::record(&generation(), PAID, 120, 30, "0"));
        let left: Value = serde_json::from_str(remaining).unwrap();
        world.stand_in.queue("/key", 200, &router::key_limits(&left));
        let result = asking(&world, PAID, Retention::ZeroData).run(explain()).await;
        assert_eq!(result.is_ok(), starts, "{remaining}");
        assert_eq!(!world.engine.created().is_empty(), starts, "{remaining}");
        if let Err(failure) = result {
            assert!(failure.problem.refusal(), "{remaining}: {failure:?}");
        }
    }
}
