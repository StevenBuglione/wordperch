//! The fake engine answers the Engine API as a real client (bollard, which the agent runtime uses) speaks it.

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::models::{ContainerCreateBody, HostConfig, VolumeCreateRequest};
use futures_util::StreamExt;
use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};

fn recorded() -> anyhow::Result<Transcript> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/intelligence/engine/hello.json"
    );
    Transcript::from_json(&serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

fn client(engine: &FakeEngine) -> anyhow::Result<Docker> {
    let socket = engine
        .socket()
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("a socket path in UTF-8"))?;
    Ok(Docker::connect_with_socket(socket, 20, bollard::API_DEFAULT_VERSION)?)
}

#[tokio::test]
async fn a_container_replays_its_recorded_transcript_and_nothing_runs() {
    let dir = std::env::temp_dir().join("fake-engine-replay");
    let engine = FakeEngine::start(Kind::Podman, &dir).unwrap();
    engine.script("localhost/agent:1", recorded().unwrap());
    let docker = client(&engine).unwrap();
    let version = docker.version().await.unwrap();
    assert_eq!(version.components.unwrap()[0].name, "Podman Engine");
    docker
        .create_volume(VolumeCreateRequest {
            name: Some("wp-agent-x".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    let body = ContainerCreateBody {
        image: Some("localhost/agent:1".into()),
        user: Some("1000:1000".into()),
        host_config: Some(HostConfig {
            network_mode: Some("none".into()),
            readonly_rootfs: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    let id = docker.create_container(None, body).await.unwrap().id;
    let attached = docker.attach_container(&id, None).await.unwrap();
    docker.start_container(&id, None).await.unwrap();
    let frames: Vec<LogOutput> = attached.output.map(Result::unwrap).collect().await;
    assert_eq!(frames.len(), 3);
    assert!(matches!(&frames[1], LogOutput::StdErr { message } if &message[..] == b"synthetic warning\n"));
    let waited: Vec<_> = docker.wait_container(&id, None).collect().await;
    // A non-zero exit is an error to bollard; it carries the recorded code.
    assert!(matches!(
        waited[0],
        Err(bollard::errors::Error::DockerContainerWaitError { code: 3, .. })
    ));
    let inspected = docker.inspect_container(&id, None).await.unwrap();
    assert_eq!(inspected.host_config.unwrap().readonly_rootfs, Some(true));
    let lines: Vec<String> = engine
        .requests()
        .iter()
        .map(wordperch_testkit::engine::Request::line)
        .collect();
    assert_eq!(
        lines,
        [
            "GET /version",
            "POST /volumes/create",
            "POST /containers/create",
            "POST /containers/c1/attach",
            "POST /containers/c1/start",
            "POST /containers/c1/wait",
            "GET /containers/c1/json"
        ]
    );
    assert_eq!(engine.created()[0]["User"], "1000:1000");
}

#[tokio::test]
async fn docker_reports_rootless_and_unknown_calls_fail() {
    let dir = std::env::temp_dir().join("fake-engine-docker");
    let engine = FakeEngine::start(Kind::Docker, &dir).unwrap();
    assert!(engine.socket().ends_with("docker.sock"));
    let docker = client(&engine).unwrap();
    let info = docker.info().await.unwrap();
    assert!(info.security_options.unwrap().iter().any(|o| o == "name=rootless"));
    assert!(docker.inspect_container("missing", None).await.is_err());
    assert!(
        docker
            .list_networks(None::<bollard::query_parameters::ListNetworksOptions>)
            .await
            .is_err()
    );
}
