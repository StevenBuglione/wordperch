//! The plugin host's lifecycle on the real schema (Kotlin's `PluginHostTest`, ported): approval, install, upgrade and
//! uninstall without a restart, a call in progress finishing on the old version, the folder as the source of truth,
//! schedules stopping with the plugin, failures contained and reported, refused packages, and the rows Kotlin reads.
//! The JVM-only cases (class loaders, the garbage collector) give way to the import allowlist.
#![allow(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::time::{Duration, SystemTime};

use common::{LAB, LAB_PERMISSIONS, Lab, ann, fixture, get, lab_with, put};
use wordperch_api::types::PluginStatus;
use wordperch_plugins::host::JAVA_PROBLEM;
use wordperch_plugins::{Caller, HostError, InvalidPlugin};

fn permissions(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_waits_for_the_owners_approval_then_runs() {
    let lab = Lab::new(|_| {});
    let info = lab.host.install(fixture("host-lab")).await.unwrap();
    assert_eq!(
        (info.status, info.file.as_str()),
        (PluginStatus::AwaitingApproval, "fixture.host-lab.wasm")
    );
    assert_eq!(info.permissions.as_deref(), Some(&permissions(LAB_PERMISSIONS)[..]));
    assert_eq!(info.granted.as_deref(), Some(&[][..]));
    assert!(lab.host.plugin(LAB).is_none());

    let partial = lab.host.approve(LAB, &permissions(&["storage"])).await.unwrap_err();
    assert_eq!(
        partial.to_string(),
        "Approve the exact permissions the plugin requests."
    );
    assert!(matches!(
        lab.host.approve("fixture.nobody", &[]).await,
        Err(HostError::NotFound)
    ));

    let info = lab.host.approve(LAB, &permissions(LAB_PERMISSIONS)).await.unwrap();
    assert_eq!((info.status, info.problem), (PluginStatus::Active, None));
    let running = lab.host.plugin(LAB).unwrap();
    assert_eq!(
        get(&running, &ann(), "count", &[], &[]).await.unwrap(),
        format!(r#"200 {{"count":1,"caller":"{}"}}"#, common::ANN)
    );
    assert!(
        lab.logged()
            .contains(&"plugin fixture.host-lab: host lab started".to_owned())
    );
    assert!(
        lab.logged()
            .contains(&"plugin fixture.host-lab 1.0.0 started with 16 extension(s)".to_owned())
    );

    // The row Kotlin reads: sorted grants, no settings yet.
    let db = rusqlite::Connection::open(lab.dir.path().join(wordperch_store::DATABASE_FILE)).unwrap();
    let row: (i64, String, String) = db
        .query_row(
            "SELECT enabled, granted_json, settings_json FROM plugin_installation WHERE id = ?",
            [LAB],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        (
            1,
            r#"["events:highlight.created","library:read","network:upstream.example","storage"]"#.into(),
            "{}".into()
        )
    );

    let info = lab.host.set_enabled(LAB, false).await.unwrap();
    assert_eq!(info.status, PluginStatus::Disabled);
    assert!(lab.host.plugin(LAB).is_none());
    assert!(running.closing());
    assert_eq!(
        get(&running, &ann(), "count", &[], &[]).await,
        Err(wordperch_plugins::CallError::Unavailable)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settings_are_checked_saved_in_order_and_read_live() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    let set = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<Vec<_>>()
    };
    let refused = lab.host.configure(LAB, &set(&[("colour", "red")])).await.unwrap_err();
    assert_eq!(refused.to_string(), "Unknown setting 'colour'.");
    let long = "x".repeat(4001);
    let refused = lab.host.configure(LAB, &set(&[("token", &long)])).await.unwrap_err();
    assert_eq!(refused.to_string(), "Setting values are limited to 4000 characters.");

    let info = lab
        .host
        .configure(LAB, &set(&[("token", "s3cr3t"), ("mode", "quiet")]))
        .await
        .unwrap();
    let settings = info.settings.unwrap();
    assert_eq!(
        (
            settings[0].spec.key.as_str(),
            settings[0].is_set,
            settings[0].value.as_deref()
        ),
        ("mode", true, Some("quiet"))
    );
    assert_eq!(
        (
            settings[1].spec.key.as_str(),
            settings[1].is_set,
            settings[1].value.as_deref()
        ),
        ("token", true, None)
    );
    assert_eq!(
        get(&running, &ann(), "setting/{key}", &[("key", "token")], &[])
            .await
            .unwrap(),
        r#"200 "s3cr3t""#
    );
    assert!(
        lab.host
            .plugin(LAB)
            .is_some_and(|now| std::sync::Arc::ptr_eq(&now, &running)),
        "settings don't restart it"
    );

    lab.host.configure(LAB, &set(&[("token", "")])).await.unwrap();
    assert_eq!(
        get(&running, &ann(), "setting/{key}", &[("key", "token")], &[])
            .await
            .unwrap(),
        "200 null"
    );
    let db = rusqlite::Connection::open(lab.dir.path().join(wordperch_store::DATABASE_FILE)).unwrap();
    let saved: String = db
        .query_row(
            "SELECT settings_json FROM plugin_installation WHERE id = ?",
            [LAB],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(saved, r#"{"mode":"quiet"}"#);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn upgrade_and_uninstall_need_no_restart_and_calls_in_progress_finish() {
    let lab = Lab::new(|_| {});
    let v1 = lab.running_lab().await;
    assert_eq!(put(&v1, &ann(), "store/{key}", "kept", "\"yes\"").await, "200 true");
    let slow = {
        let v1 = v1.clone();
        tokio::spawn(async move { get(&v1, &ann(), "sleep", &[], &[("ms", "800")]).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;

    let info = lab.host.install(lab_with("2.0.0", LAB, LAB_PERMISSIONS)).await.unwrap();
    assert_eq!(
        (info.version.as_str(), info.status),
        ("2.0.0", PluginStatus::Active),
        "same permissions: no new approval"
    );
    let v2 = lab.host.plugin(LAB).unwrap();
    assert_eq!(v2.version(), "2.0.0");
    assert!(v1.closing());
    assert_eq!(
        slow.await.unwrap().unwrap(),
        "200 true",
        "the call in progress finished on 1.0.0"
    );
    assert_eq!(
        get(&v2, &ann(), "store/{key}", &[("key", "kept")], &[]).await.unwrap(),
        r#"200 "\"yes\"""#
    );

    let more = lab.host.install(lab_with("2.1.0", LAB, &["storage"])).await.unwrap();
    assert_eq!(
        more.status,
        PluginStatus::Active,
        "fewer permissions are still all granted"
    );
    let wider = lab
        .host
        .install(lab_with("3.0.0", LAB, &["storage", "text:read"]))
        .await
        .unwrap();
    assert_eq!(
        wider.status,
        PluginStatus::AwaitingApproval,
        "a new permission waits for the owner"
    );
    assert!(lab.host.plugin(LAB).is_none());

    assert!(lab.host.uninstall(LAB, true).await.unwrap());
    assert_eq!(lab.host.list().unwrap().len(), 0);
    assert_eq!(lab.row(LAB, "kept").as_deref(), Some("\"yes\""), "kept data survives");
    lab.host.install(fixture("host-lab")).await.unwrap();
    assert!(lab.host.uninstall(LAB, false).await.unwrap());
    assert_eq!(lab.row(LAB, "kept"), None);
    assert!(!lab.host.uninstall(LAB, false).await.unwrap());
    assert!(
        std::fs::read_dir(lab.host.directory().join(".incoming"))
            .unwrap()
            .next()
            .is_none()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_folder_is_the_source_of_truth() {
    let lab = Lab::new(|_| {});
    lab.host.watch();
    let folder = lab.host.directory().to_owned();
    std::fs::write(folder.join("copied.wasm"), fixture("host-lab")).unwrap();
    std::fs::write(folder.join("junk.wasm"), b"not a plugin").unwrap();
    std::fs::write(folder.join("again.wasm"), lab_with("1.0.1", LAB, LAB_PERMISSIONS)).unwrap();
    std::fs::write(folder.join("openlibrary.jar"), b"PK\x03\x04").unwrap();
    let listed = wait_for(&lab, |list| list.len() == 4).await;
    let shape: Vec<(String, String, PluginStatus, Option<String>)> = listed
        .into_iter()
        .map(|info| (info.id, info.file, info.status, info.problem))
        .collect();
    assert_eq!(
        shape,
        [
            (LAB.into(), "again.wasm".into(), PluginStatus::AwaitingApproval, None),
            (
                "copied.wasm".into(),
                "copied.wasm".into(),
                PluginStatus::Invalid,
                Some(format!("Another file already provides '{LAB}'."))
            ),
            (
                "junk.wasm".into(),
                "junk.wasm".into(),
                PluginStatus::Invalid,
                Some("The file is not a WebAssembly component.".into())
            ),
            (
                "openlibrary".into(),
                "openlibrary.jar".into(),
                PluginStatus::Failed,
                Some(JAVA_PROBLEM.into())
            ),
        ]
    );
    lab.host.approve(LAB, &permissions(LAB_PERMISSIONS)).await.unwrap();
    assert!(lab.host.plugin(LAB).is_some());
    for name in ["copied.wasm", "again.wasm", "junk.wasm"] {
        std::fs::remove_file(folder.join(name)).unwrap();
    }
    let listed = wait_for(&lab, |list| list.len() == 1).await;
    assert_eq!(listed[0].id, "openlibrary");
    assert!(lab.host.plugin(LAB).is_none(), "deleting the file stopped it");
    assert!(
        lab.host.uninstall("openlibrary", false).await.unwrap(),
        "a JVM leftover can be removed"
    );
    assert_eq!(lab.host.list().unwrap().len(), 0);
    lab.host.close().await;
}

async fn wait_for(
    lab: &Lab,
    done: impl Fn(&[wordperch_api::types::PluginInfo]) -> bool,
) -> Vec<wordperch_api::types::PluginInfo> {
    for _ in 0..100 {
        let list = lab.host.list().unwrap();
        if done(&list) {
            return list;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the folder was never picked up: {:?}", lab.host.list());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_being_copied_is_read_once_it_settles() {
    let lab = Lab::new(|options| options.settle = Duration::from_secs(60));
    let folder = lab.host.directory().to_owned();
    std::fs::write(folder.join("lab.wasm"), fixture("host-lab")).unwrap();
    assert_eq!(lab.host.reconcile().await.unwrap().len(), 0, "still being copied");
    let file = std::fs::File::options()
        .write(true)
        .open(folder.join("lab.wasm"))
        .unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(120)).unwrap();
    assert_eq!(lab.host.reconcile().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn schedules_tick_and_stop_with_the_plugin() {
    let lab = Lab::new(|_| {});
    lab.host.install(fixture("host-lab")).await.unwrap();
    lab.host
        .configure(LAB, &[("mode".into(), "tick".into())])
        .await
        .unwrap();
    lab.host.approve(LAB, &permissions(LAB_PERMISSIONS)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let ticks: u32 = lab.row(LAB, "tick").unwrap().parse().unwrap();
    assert!((1..=3).contains(&ticks), "{ticks} ticks");
    lab.host.set_enabled(LAB, false).await.unwrap();
    let stopped = lab.row(LAB, "tick");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(lab.row(LAB, "tick"), stopped);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn start_failures_and_refused_contributions_leave_the_plugin_failed() {
    let lab = Lab::new(|_| {});
    lab.host.install(fixture("host-lab")).await.unwrap();
    for (mode, problem) in [
        ("fail", "Could not start: failed on purpose"),
        (
            "greedy",
            "Could not start: The owner has not granted 'events:book.finished'.",
        ),
        (
            "clash",
            "Could not start: The endpoint GET count is already registered.",
        ),
    ] {
        lab.host.configure(LAB, &[("mode".into(), mode.into())]).await.unwrap();
        let info = lab.host.approve(LAB, &permissions(LAB_PERMISSIONS)).await.unwrap();
        assert_eq!(
            (info.status, info.problem.as_deref()),
            (PluginStatus::Failed, Some(problem)),
            "{mode}"
        );
        assert!(lab.host.plugin(LAB).is_none());
        assert_eq!(
            lab.host.reconcile().await.unwrap()[0].status,
            PluginStatus::Failed,
            "not retried until changed"
        );
    }
    let info = lab
        .host
        .configure(LAB, &[("mode".into(), String::new())])
        .await
        .unwrap();
    assert_eq!(info.status, PluginStatus::Active);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn packages_reaching_beyond_the_plugin_api_are_refused() {
    let lab = Lab::new(|_| {});
    let refused = |result: Result<_, HostError>| match result {
        Err(HostError::Package(InvalidPlugin(reason))) => reason,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(lab.host.install(fixture("host-foreign")).await),
        "The plugin imports fixture:foreign/env, which is not part of the WordPerch plugin API."
    );
    assert_eq!(
        refused(lab.host.install(b"\0asm\x01\0\0\0".to_vec().into()).await),
        "This is a WebAssembly module, not a component."
    );
    assert_eq!(lab.host.list().unwrap().len(), 0, "nothing refused reaches the folder");

    let production = Lab::new(|options| *options = wordperch_plugins::Options::default());
    assert_eq!(
        refused(production.host.install(fixture("host-lab")).await),
        "The plugin imports wordperch:plugin/testing@2.0.0, which is not part of the WordPerch plugin API."
    );
    let probe = production.host.install(fixture("probe")).await.unwrap();
    assert_eq!(
        (probe.id.as_str(), probe.status),
        ("fixture.probe", PluginStatus::AwaitingApproval)
    );
    production.host.approve("fixture.probe", &[]).await.unwrap();
    let running = production.host.plugin("fixture.probe").unwrap();
    let pong = get(&running, &Caller::Owner, "ping/{name}", &[("name", "wren")], &[])
        .await
        .unwrap();
    assert_eq!(pong, r#"200 {"pong":"wren","caller":"owner","at":1766000000}"#);
}
