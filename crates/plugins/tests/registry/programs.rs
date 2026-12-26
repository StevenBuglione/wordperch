use serde_json::json;
use wordperch_plugins::release::Platform;
use wordperch_testkit::registry::Signing;

use super::channel::{FORMAT, UNSIGNED, wasm_refused};
use super::signed::{Ask, CODEX, CURATOR, Companion, Draft, PUBLISHER, RIVAL, SCENARIOS, codex, each_refused};
use super::world;

async fn native_refused(cases: Vec<(&str, Draft, &str)>) {
    let w = world(Vec::new());
    each_refused(&w, &Ask::native(&w), &Draft::native(), cases).await;
}

#[tokio::test]
async fn a_program_brings_the_recipe_its_own_publisher_signed() {
    let w = world(Vec::new());
    Draft::native().publish(&w);
    let found = Ask::native(&w).verify(&w).await.unwrap();
    assert_eq!(found.recipe.as_deref(), Some(b"{\"steps\":[]}".as_slice()));
    assert_eq!(found.descriptor.program.as_deref(), Some("codex"));
    assert_eq!(found.targets, [(CODEX.to_owned(), Platform::LinuxAmd64)]);
}

fn recipe(change: impl FnOnce(&mut Companion)) -> Draft {
    Draft::native().offering(|offer| change(offer.recipe.as_mut().unwrap()))
}

#[tokio::test]
async fn program_inputs_from_anyone_else_or_too_large_are_refused() {
    native_refused(vec![
        (
            "another publisher",
            recipe(|r| r.signing = RIVAL),
            "The program inputs have a different publisher.",
        ),
        ("the curator", recipe(|r| r.signing = CURATOR), UNSIGNED),
        ("unsigned", recipe(|r| r.signing = Signing::Unsigned), UNSIGNED),
        ("wrong kind", recipe(|r| r.media = SCENARIOS), FORMAT),
        (
            "too large",
            recipe(|r| r.body = vec![b' '; 64 * 1024 + 1]),
            "The program recipe is too large.",
        ),
        (
            "elsewhere",
            Draft::native().offering(|o| {
                o.release.edit = |r| r["inputs"]["recipe"]["repository"] = json!("elsewhere/recipe");
            }),
            "Each artifact needs a SHA-256 digest and a path in this namespace.",
        ),
    ])
    .await;
}

#[tokio::test]
async fn the_largest_recipe_is_accepted() {
    let w = world(Vec::new());
    recipe(|r| r.body = vec![b' '; 64 * 1024]).publish(&w);
    let found = Ask::native(&w).verify(&w).await.unwrap();
    assert_eq!(found.recipe.map(|body| body.len()), Some(64 * 1024));
}

fn scenarios(second: &str) -> Companion {
    let answer = json!({"line": json!({"id": 1, "result": {}}).to_string()});
    let body = json!({"scenarios": [{"name": "start", "operation": "conversation",
        "initial": [{"write": "initialize"}],
        "steps": [{"send": answer, "expect": [{"write": "initialized"}, {"write": second}]}]}]});
    Companion {
        media: SCENARIOS,
        signing: PUBLISHER,
        body: body.to_string().into_bytes(),
    }
}

#[tokio::test]
async fn a_programs_transcript_is_replayed_against_the_package_itself() {
    let with = |suite: Companion| {
        Draft::native().offering(|offer| {
            offer.package = codex();
            offer.suite = Some(suite);
        })
    };
    let w = world(Vec::new());
    let cases = vec![(
        "changed protocol",
        with(scenarios("unsafe_tool")),
        "The program transcript no longer produces the expected events.",
    )];
    each_refused(&w, &Ask::native(&w), &with(scenarios("account/read")), cases).await;
}

#[tokio::test]
async fn a_plugin_without_a_program_has_no_transcript() {
    wasm_refused(vec![(
        "suite",
        Draft::good().offering(|offer| offer.suite = Some(scenarios("account/read"))),
        "Only harnesses can declare program transcripts.",
    )])
    .await;
}
