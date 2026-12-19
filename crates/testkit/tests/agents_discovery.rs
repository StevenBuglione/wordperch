use wordperch_agents::discovery::{EngineKind, EngineStatus, NONE, candidates, current_uid, detect};
use wordperch_testkit::engine::{FakeEngine, Kind};

#[tokio::test]
async fn rootless_podman_and_docker_are_found_at_their_standard_sockets() {
    let dir = tempfile::tempdir().unwrap();
    let uid = current_uid();
    let places = candidates(Some(dir.path()))[..2].to_vec();
    let none = detect(&places, false, uid).await;
    assert!(matches!(&none, EngineStatus::Unavailable(r) if r == NONE));
    for (kind, expected) in [(Kind::Podman, EngineKind::Podman), (Kind::Docker, EngineKind::Docker)] {
        let engine = FakeEngine::start(kind, dir.path()).unwrap();
        let EngineStatus::Ready { facts, warning, .. } = detect(&places, false, uid).await else {
            panic!("no engine");
        };
        assert_eq!(facts.kind, expected);
        assert!(facts.rootless);
        assert_eq!(facts.architecture, "amd64");
        assert_eq!(facts.api_version, "1.41");
        assert_eq!(warning, None);
        drop(engine);
    }
    let _engine = FakeEngine::start(Kind::Podman, dir.path()).unwrap();
    let other = detect(&places[..1], false, uid.map(|u| u + 1)).await;
    assert!(matches!(other, EngineStatus::Unavailable(r) if r == NONE));
}
