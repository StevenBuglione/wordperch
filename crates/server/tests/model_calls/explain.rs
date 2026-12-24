use crate::*;
use wordperch_intelligence::providers::claude::ClaudeProvider;
use wordperch_intelligence::providers::hosting::Hosting;

struct Plain(Arc<wordperch_intelligence::tasks::store::Handle>);

impl Receipt<wordperch_store::Sqlite, wordperch_intelligence::Intelligence> for Plain {
    fn sending(&self) -> std::pin::Pin<Box<dyn Future<Output = wordperch_store::Result<()>> + Send + '_>> {
        Box::pin(async { Ok(()) })
    }
    fn ceiling(&self) -> Option<i64> {
        None
    }
    fn reference(&self, _id: &str) {}
    fn settle(&self, _outcome: Outcome) {}
    fn task(&self) -> &Arc<wordperch_intelligence::tasks::store::Handle> {
        &self.0
    }
}

fn study(lens: Option<&str>, passages: &[&str]) -> TaskRequest {
    TaskRequest {
        study: Some(StudySpec {
            mode: "explain".into(),
            count: 1,
            lens: lens.map(str::to_owned),
            depth: None,
            focus: vec![],
        }),
        ..TaskRequest::new("ann", "explain", passages.iter().map(|p| (*p).to_owned()).collect())
    }
}

#[tokio::test]
async fn a_plan_route_answers_a_plain_explain_as_one_item() {
    let (_dir, store) = store();
    let tasks = Tasks::new(store);
    let handle = tasks
        .start(Start::new(Some("ann".into()), OP, TaskKind::Explain, "Explain"))
        .unwrap();
    let receipt = Plain(handle);
    let (scripted, entry) = account("claude", vec![capability("explain", false)]);
    let route = routes::claude(
        entry,
        &ClaudeProvider::new(
            Hosting::unavailable(),
            wordperch_intelligence::providers::claude::Times::default(),
        ),
    );
    assert!(
        route.explains_plainly
            && route.chooses_model
            && route.accepts("ann", "sonnet")
            && !route.accepts("ann", "gpt-4")
    );
    assert_eq!(route.models("ann")[0].id, "haiku");
    let earlier = "The sky was clear at noon.";
    let result = route
        .run("ann", study(None, &[earlier, PASSAGE]), &receipt)
        .await
        .unwrap();
    assert_eq!(
        result.draft,
        Draft::StudySet(vec![StudyItem {
            passage: 1,
            kind: "Meaning".into(),
            point: "She went ahead of the weather.".into(),
            prompt: String::new(),
            quote: "before the storm".into(),
        }])
    );
    let seen = scripted.seen.lock().unwrap().clone();
    assert_eq!(
        seen[0].passages,
        [format!("{earlier}\n\n{PASSAGE}")],
        "one explanation of every passage"
    );
    drop(route.run("ann", study(Some("plot"), &[PASSAGE]), &receipt).await);
    let seen = scripted.seen.lock().unwrap().clone();
    assert_eq!(
        (seen.len(), seen[1].passages.as_slice()),
        (2, &[PASSAGE.to_owned()][..]),
        "any other set goes to the program as it was asked"
    );
    let plain = route
        .run(
            "ann",
            TaskRequest::new("ann", "explain", vec![PASSAGE.into()]),
            &receipt,
        )
        .await
        .unwrap();
    assert!(
        matches!(plain.draft, Draft::Explanation { .. }),
        "a plain request passes through"
    );
}
