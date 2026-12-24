use std::fmt::Debug;
use std::sync::Arc;

use wordperch_contract::types::PluginStatus;
use wordperch_core::db::Db;

use super::{
    Bench, GREETER, GREETER_PERMISSIONS, MINIMAL, VIEWS, approved, developing, empty, held, invalid, not_found, opened,
    some, strings,
};
use crate::contract::running::greet;
use crate::host::{Host, HostError};
use crate::library::Caller;
use crate::running::{CallError, Running};

const NOBODY: &str = "fixture.nobody";

pub async fn an_empty_folder_holds_no_plugins<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    empty("reconcile", &held("reconcile", host.reconcile().await)?);
    empty("list", &held("list", host.list())?);
    assert_eq!(held("info", host.info(NOBODY))?, None);
    empty("running", &host.running());
    assert!(host.plugin(NOBODY).is_none());
    not_found("approve", &host.approve(NOBODY, &[]).await);
    not_found("enable", &host.set_enabled(NOBODY, true).await);
    not_found("configure", &host.configure(NOBODY, &[]).await);
    assert!(!held("uninstall", host.uninstall(NOBODY, false).await)?);
    host.close().await;
    Ok(())
}

pub async fn inspecting_reads_a_package_without_installing_it<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    let inspected = held("inspect", host.inspect(Arc::clone(&bench.packages.greeter)).await)?;
    assert_eq!(inspected.id, GREETER);
    assert_eq!(inspected.sha256.len(), 64, "{}", inspected.sha256);
    assert!(
        inspected
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "{}",
        inspected.sha256
    );
    let upgrade = held(
        "inspect the upgrade",
        host.inspect(Arc::clone(&bench.packages.greeter_upgrade)).await,
    )?;
    assert_eq!(upgrade.id, GREETER);
    assert_ne!(upgrade.sha256, inspected.sha256);
    assert!(host.inspect(Arc::from(&b"not a plugin"[..])).await.is_err());
    empty("inspecting installs nothing", &held("list", host.list())?);
    assert!(host.install(Arc::from(&b"not a plugin"[..])).await.is_err());
    empty("a refused package is not installed", &held("list", host.list())?);
    host.close().await;
    Ok(())
}

pub async fn a_plugin_asking_for_permissions_waits_for_approval<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    let waiting = held("install", host.install(Arc::clone(&bench.packages.greeter)).await)?;
    assert_eq!(
        (waiting.id.as_str(), waiting.status),
        (GREETER, PluginStatus::AwaitingApproval)
    );
    assert_eq!(waiting.version, "1.0.0");
    assert_eq!(waiting.permissions, Some(strings(GREETER_PERMISSIONS)));
    assert_eq!(waiting.granted, Some(Vec::new()));
    assert!(host.plugin(GREETER).is_none());
    assert_eq!(held("info", host.info(GREETER))?, Some(waiting));
    invalid("approve too little", host.approve(GREETER, &[]).await)?;
    invalid(
        "approve too much",
        host.approve(GREETER, &strings(&["storage", "library:read"])).await,
    )?;
    assert!(host.plugin(GREETER).is_none());
    let active = held("approve", host.approve(GREETER, &strings(GREETER_PERMISSIONS)).await)?;
    assert_eq!((active.status, active.problem.as_deref()), (PluginStatus::Active, None));
    assert_eq!(active.granted, Some(strings(GREETER_PERMISSIONS)));
    let running = some("running", host.plugin(GREETER))?;
    assert_eq!((running.id(), running.name()), (GREETER, "Greeter"));
    assert_eq!(
        running.granted().iter().map(String::as_str).collect::<Vec<_>>(),
        GREETER_PERMISSIONS
    );
    assert_eq!(held("list", host.list())?, [active]);
    host.close().await;
    Ok(())
}

pub async fn a_plugin_asking_for_nothing_still_waits_for_the_owner<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    let minimal = held("install", host.install(Arc::clone(&bench.packages.minimal)).await)?;
    assert_eq!(
        (minimal.id.as_str(), minimal.status),
        (MINIMAL, PluginStatus::AwaitingApproval)
    );
    assert_eq!(
        (minimal.permissions, minimal.granted),
        (Some(Vec::new()), Some(Vec::new()))
    );
    assert!(host.plugin(MINIMAL).is_none());
    let active = held("approve", host.approve(MINIMAL, &[]).await)?;
    assert_eq!(active.status, PluginStatus::Active);
    approved::<D, H>(&host, &bench.packages.views, VIEWS, &[]).await?;
    let mut running: Vec<String> = host.running().iter().map(|plugin| plugin.id().to_owned()).collect();
    running.sort();
    assert_eq!(running, [MINIMAL, VIEWS]);
    let contributions = some("minimal", host.plugin(MINIMAL))?.contributions().clone();
    assert!(contributions.endpoints.is_empty() && contributions.views.is_empty());
    assert!(contributions.hooks.is_empty() && contributions.schedules.is_empty());
    let listed: Vec<String> = held("list", host.list())?.into_iter().map(|info| info.id).collect();
    assert_eq!(listed.len(), 2, "{listed:?}");
    host.close().await;
    Ok(())
}

pub async fn disabling_stops_a_plugin_and_enabling_starts_it<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let before = some("running", host.plugin(GREETER))?;
    assert_eq!(
        greet(&*before, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 1))
    );
    let disabled = held("disable", host.set_enabled(GREETER, false).await)?;
    assert_eq!(disabled.status, PluginStatus::Disabled);
    assert!(host.plugin(GREETER).is_none());
    empty("running", &host.running());
    assert_eq!(greet(&*before, &Caller::ServerCode).await?, Err(CallError::Unavailable));
    let enabled = held("enable", host.set_enabled(GREETER, true).await)?;
    assert_eq!(enabled.status, PluginStatus::Active);
    assert_eq!(
        enabled.granted,
        Some(strings(GREETER_PERMISSIONS)),
        "the grant survives"
    );
    let after = some("running again", host.plugin(GREETER))?;
    assert_eq!(greet(&*after, &Caller::ServerCode).await?, Ok(("Hello, Ada".into(), 2)));
    host.close().await;
    Ok(())
}

pub async fn settings_a_plugin_does_not_declare_are_refused<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let refused = invalid(
        "configure",
        host.configure(GREETER, &[("colour".into(), "blue".into())]).await,
    )?;
    assert_eq!(refused, "Unknown setting 'colour'.");
    let unchanged = held("configure nothing", host.configure(GREETER, &[]).await)?;
    assert_eq!(unchanged.status, PluginStatus::Active);
    assert_eq!(unchanged.settings.unwrap_or_default(), Vec::new());
    host.close().await;
    Ok(())
}

pub async fn an_upgrade_keeps_the_grant_and_the_data<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    let first = some("version 1", host.plugin(GREETER))?;
    assert_eq!(greet(&*first, &Caller::ServerCode).await?, Ok(("Hello, Ada".into(), 1)));
    let upgraded = held(
        "upgrade",
        host.install(Arc::clone(&bench.packages.greeter_upgrade)).await,
    )?;
    assert_eq!(
        (upgraded.version.as_str(), upgraded.status),
        ("2.0.0", PluginStatus::Active),
        "the same permissions need no new approval"
    );
    let second = some("version 2", host.plugin(GREETER))?;
    assert_eq!(greet(&*second, &Caller::ServerCode).await?, Ok(("Hola, Ada".into(), 2)));
    assert_eq!(held("list", host.list())?.len(), 1);
    host.close().await;
    Ok(())
}

pub async fn uninstalling_keeps_or_deletes_the_data<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    let reinstalled = async || -> Result<i64, String> {
        approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
        let running = some("running", host.plugin(GREETER))?;
        Ok(held("greet", greet(&*running, &Caller::ServerCode).await?)?.1)
    };
    assert_eq!(reinstalled().await?, 1);
    assert!(held("uninstall keeping data", host.uninstall(GREETER, true).await)?);
    empty("list", &held("list", host.list())?);
    assert!(host.plugin(GREETER).is_none());
    assert_eq!(held("info", host.info(GREETER))?, None);
    assert_eq!(reinstalled().await?, 2, "the kept count goes on");
    assert!(held("uninstall deleting data", host.uninstall(GREETER, false).await)?);
    assert!(!held("uninstall again", host.uninstall(GREETER, false).await)?);
    assert_eq!(reinstalled().await?, 1, "the count starts again");
    host.close().await;
    Ok(())
}

pub async fn a_new_host_on_the_same_folder_finds_its_plugins<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let first = developing::<D, H>(bench).await?;
    approved::<D, H>(&first, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    approved::<D, H>(&first, &bench.packages.minimal, MINIMAL, &[]).await?;
    held("disable", first.set_enabled(MINIMAL, false).await)?;
    first.close().await;
    let second = developing::<D, H>(bench).await?;
    let mut found: Vec<(String, PluginStatus)> = held("reconcile", second.reconcile().await)?
        .into_iter()
        .map(|info| (info.id, info.status))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        found,
        [
            (GREETER.to_owned(), PluginStatus::Active),
            (MINIMAL.to_owned(), PluginStatus::Disabled)
        ]
    );
    let running = some("running", second.plugin(GREETER))?;
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 1))
    );
    assert!(second.plugin(MINIMAL).is_none());
    second.close().await;
    Ok(())
}

pub async fn plugins_wordperch_has_not_reviewed_run_only_in_developer_mode<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = opened::<D, H>(bench)?;
    assert!(!held("the setting", host.developer())?.on, "off by default");
    let greeter = || Arc::clone(&bench.packages.greeter);
    assert!(matches!(host.install(greeter()).await, Err(HostError::Package(_))));
    empty("nothing was installed", &held("list", host.list())?);

    host.close().await;
    Ok(())
}

pub async fn turning_developer_plugins_off_stops_them_and_keeps_their_data<D: Db, H: Host<D>>(
    bench: &Bench<D::Store>,
) -> Result<(), String>
where
    D::Failure: Debug,
{
    let host = developing::<D, H>(bench).await?;
    let info = approved::<D, H>(&host, &bench.packages.greeter, GREETER, GREETER_PERMISSIONS).await?;
    assert_eq!((info.status, info.reviewed), (PluginStatus::Active, Some(false)));
    let running = some("running", host.plugin(GREETER))?;
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 1))
    );

    held("stop", host.set_developer(false).await)?;
    assert!(host.plugin(GREETER).is_none());
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Err(CallError::Unavailable)
    );
    let stopped = some("listed", held("info", host.info(GREETER))?)?;
    assert_eq!(stopped.status, PluginStatus::Disabled);
    assert!(stopped.problem.is_some());
    assert_eq!(stopped.granted, Some(strings(GREETER_PERMISSIONS)), "the grant stays");
    assert!(host.approve(GREETER, &strings(GREETER_PERMISSIONS)).await.is_err());

    held("allow again", host.set_developer(true).await)?;
    let running = some("running again", host.plugin(GREETER))?;
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 2))
    );
    host.close().await;
    Ok(())
}
