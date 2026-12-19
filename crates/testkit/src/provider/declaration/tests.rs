use super::{
    AccountModel, Branding, Declaration, Destination, Disclosure, Execution, MODALITY_TASKS, Modality, SPEECH,
    TaskCapability,
};

#[test]
fn hosts_and_sites_are_matched_by_domain() {
    let declaration = Declaration {
        id: "fake".into(),
        label: "Fake".into(),
        execution: Execution::InProcess,
        destination: Destination::Remote,
        recipient: "example".into(),
        payer: "none".into(),
        account: AccountModel::ReaderKey,
        tasks: vec![TaskCapability::text("explain")],
        disclosure: Disclosure {
            cost: "Free.".into(),
            data_handling: "Nothing kept.".into(),
            licensing: "Tests.".into(),
            sign_in: Some("A key.".into()),
        },
        recipe: None,
        device_sign_in: None,
        hosts: vec!["api.example.com".into(), "*.cdn.example.org".into()],
        branding: Some(Branding {
            monogram: "FK".into(),
            site: Some("platform.example.com".into()),
            via: None,
        }),
        models: None,
        actions: Vec::new(),
    };
    assert_eq!(declaration.problems(), Vec::<String>::new());
    assert!(declaration.declares("API.example.com"));
    assert!(declaration.declares("x.cdn.example.org"));
    assert!(!declaration.declares("example.com"));
    assert!(declaration.reaches("example.com"));
    assert!(!declaration.reaches("other.net"));
    let mut harness = declaration.clone();
    harness.execution = Execution::Harness;
    assert!(harness.problems().contains(&"a harness needs a recipe".to_owned()));
    assert!(
        harness
            .problems()
            .contains(&"a harness lists its hosts in its recipe's egress".to_owned())
    );
}

#[test]
fn modality_tasks_take_exactly_their_modalities() {
    for task in MODALITY_TASKS {
        assert_eq!(
            TaskCapability::modality(task).problems(),
            Vec::<String>::new(),
            "{task}"
        );
    }
    let mut wrong = TaskCapability::modality(SPEECH);
    wrong.input.push(Modality::Image);
    assert_eq!(wrong.problems().len(), 1);
    let mut live = TaskCapability::text("explain");
    live.live = true;
    assert!(live.problems().len() >= 2);
}
