use std::fmt::Debug;
use std::sync::Arc;

use wordperch_contract::types::PluginStatus;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

use super::{
    Bench, GREETER, GREETER_PERMISSIONS, MINIMAL, OTHER, READER, approved, developing, empty, held, some, strings,
};
use crate::contract::running::greet;
use crate::host::Host;
use crate::library::Caller;
use crate::registry::wire::{InstallRequest, Listing, ListingEntry, RegistryInput, RegistryOut};
use crate::registry::{Error, Registries};

const NOBODY: &str = "fixture.nobody";

fn refused<T: Debug, F: Debug>(step: &str, result: Result<T, Error<F>>) -> Result<(&'static str, u16), String> {
    match result {
        Err(Error::Refused(failure)) => Ok((failure.code, failure.status)),
        other => Err(format!("{step}: {other:?}")),
    }
}

fn input(bench: &Bench<impl Sized>, label: &str, keys: &[&str]) -> RegistryInput {
    RegistryInput {
        channel: None,
        access: None,
        label: label.to_owned(),
        url: bench.registry.url.clone(),
        public_keys: strings(keys),
    }
}

fn wanted(version: &str, permissions: &[&str]) -> InstallRequest {
    InstallRequest {
        plugin: GREETER.to_owned(),
        version: version.to_owned(),
        permissions: strings(permissions),
    }
}

fn added<D: Db, R: Registries<D>>(bench: &Bench<D::Store>, registries: &R) -> Result<RegistryOut, String>
where
    D::Failure: Debug,
{
    held("add", registries.add(&input(bench, "Stand-in", &[&bench.registry.key])))
}

async fn installed<D, H, R>(registries: &R, registry: &str, host: &H) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let request = wanted("1.0.0", GREETER_PERMISSIONS);
    let info = held("install", registries.install(registry, &request, host).await)?;
    assert_eq!((info.id.as_str(), info.status), (GREETER, PluginStatus::Active));
    assert_eq!(
        info.granted,
        Some(strings(GREETER_PERMISSIONS)),
        "the owner approved the listing"
    );
    Ok(())
}

fn greeter_entry<'l>(listing: &'l Listing, registry: &RegistryOut) -> Result<&'l ListingEntry, String> {
    assert_eq!(&listing.registry, registry);
    let entry = some("the greeter", listing.plugins.iter().find(|entry| entry.id == GREETER))?;
    assert_eq!(entry.version, "1.0.0");
    assert_eq!(entry.permissions, strings(GREETER_PERMISSIONS));
    assert!(entry.compatible, "{entry:?}");
    assert!(entry.signed_by.is_some(), "{entry:?}");
    Ok(entry)
}

fn offered<D, H, R>(registries: &R, reader: &str, host: &H) -> Result<Vec<(String, bool)>, String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    Ok(held("for a reader", registries.for_reader(reader, host))?
        .plugins
        .into_iter()
        .map(|plugin| (plugin.id, plugin.on))
        .collect())
}

pub async fn registries_are_checked_added_and_removed<D, H, R>(
    bench: &Bench<D::Store>,
    reaching: impl Fn(Arc<D::Store>) -> R,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let plain = held("registries", R::new(Arc::clone(&bench.store)))?;
    empty("list", &held("list", plain.registries())?.registries);
    let key = bench.registry.key.as_str();
    let mut http = input(bench, "Stand-in", &[key]);
    http.url = format!("http://{}", http.url);
    assert_eq!(refused("a plain address", plain.add(&http))?, ("invalid_registry", 422));
    let registries = reaching(Arc::clone(&bench.store));
    for (step, label, keys) in [
        ("a blank label", "  ", vec![key]),
        ("no keys", "Stand-in", Vec::new()),
        ("too many keys", "Stand-in", vec![key; 6]),
    ] {
        assert_eq!(
            refused(step, registries.add(&input(bench, label, &keys)))?,
            ("invalid_registry", 422)
        );
    }
    assert_eq!(
        refused("a bad key", registries.add(&input(bench, "Stand-in", &["not a key"])))?,
        ("invalid_registry_key", 422)
    );
    let registry = held("add", registries.add(&input(bench, "  Stand-in  ", &[key, key])))?;
    assert_eq!(
        (registry.label.as_str(), registry.url.as_str()),
        ("Stand-in", bench.registry.url.as_str())
    );
    assert_eq!(registry.keys.len(), 1, "a repeated key is kept once");
    assert_eq!(
        held("list", registries.registries())?.registries,
        std::slice::from_ref(&registry)
    );
    assert_eq!(
        refused("the same address", registries.add(&input(bench, "Again", &[key])))?,
        ("registry_exists", 409)
    );
    assert!(held("remove", registries.remove(&registry.id))?);
    assert!(!held("remove again", registries.remove(&registry.id))?);
    empty("list", &held("list", registries.registries())?.registries);
    let host = developing::<D, H>(bench).await?;
    assert_eq!(
        refused(
            "a removed registry",
            registries.listing(&registry.id, &host, Language::English).await
        )?,
        ("registry_not_found", 404)
    );
    host.close().await;
    Ok(())
}

pub async fn a_listed_plugin_installs_through_the_host<D, H, R>(
    bench: &Bench<D::Store>,
    reaching: impl Fn(Arc<D::Store>) -> R,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let host = developing::<D, H>(bench).await?;
    let registries = reaching(Arc::clone(&bench.store));
    let registry = added::<D, R>(bench, &registries)?;
    let listing = held(
        "listing",
        registries.listing(&registry.id, &host, Language::English).await,
    )?;
    let entry = greeter_entry(&listing, &registry)?;
    assert_eq!((entry.installed.as_deref(), entry.action.as_str()), (None, "install"));
    installed::<D, H, R>(&registries, &registry.id, &host).await?;
    let running = some("running", host.plugin(GREETER))?;
    assert_eq!(
        greet(&*running, &Caller::ServerCode).await?,
        Ok(("Hello, Ada".into(), 1))
    );
    let again = held(
        "listing again",
        registries.listing(&registry.id, &host, Language::English).await,
    )?;
    let entry = greeter_entry(&again, &registry)?;
    assert_eq!(
        (entry.installed.as_deref(), entry.action.as_str()),
        (Some("1.0.0"), "installed")
    );
    let request = wanted("1.0.0", GREETER_PERMISSIONS);
    assert_eq!(
        refused(
            "an installed version",
            registries.install(&registry.id, &request, &host).await
        )?,
        ("plugin_installed", 409)
    );
    host.close().await;
    Ok(())
}

pub async fn an_install_must_match_its_listing<D, H, R>(
    bench: &Bench<D::Store>,
    reaching: impl Fn(Arc<D::Store>) -> R,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let host = developing::<D, H>(bench).await?;
    let registries = reaching(Arc::clone(&bench.store));
    let registry = added::<D, R>(bench, &registries)?;
    for (step, request, refusal) in [
        ("other permissions", wanted("1.0.0", &[]), ("permissions_changed", 409)),
        (
            "an unlisted version",
            wanted("9.9.9", GREETER_PERMISSIONS),
            ("registry_plugin_not_found", 404),
        ),
    ] {
        assert_eq!(
            refused(step, registries.install(&registry.id, &request, &host).await)?,
            refusal
        );
    }
    let request = wanted("1.0.0", GREETER_PERMISSIONS);
    assert_eq!(
        refused("an unknown registry", registries.install(NOBODY, &request, &host).await)?,
        ("registry_not_found", 404)
    );
    empty("nothing refused was installed", &held("list", host.list())?);
    assert!(host.plugin(GREETER).is_none());
    host.close().await;
    Ok(())
}

pub async fn readers_choose_registry_plugins_and_the_gate_follows<D, H, R>(
    bench: &Bench<D::Store>,
    reaching: impl Fn(Arc<D::Store>) -> R,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let host = developing::<D, H>(bench).await?;
    let registries = reaching(Arc::clone(&bench.store));
    approved::<D, H>(&host, &bench.packages.minimal, MINIMAL, &[]).await?;
    let registry = added::<D, R>(bench, &registries)?;
    installed::<D, H, R>(&registries, &registry.id, &host).await?;
    let gate = |owner: bool, reader: Option<&str>| held("gate", registries.gate(owner, reader));
    assert!(gate(true, None)?.serves(GREETER), "the owner sees everything");
    assert!(
        !gate(false, Some(READER))?.serves(GREETER),
        "a reader turns it on first"
    );
    assert!(
        gate(false, Some(READER))?.serves(MINIMAL),
        "a plugin from elsewhere serves everyone"
    );
    assert_eq!(
        offered::<D, H, R>(&registries, READER, &host)?,
        [(GREETER.to_owned(), false)]
    );
    let chosen = held("choose", registries.choose(READER, GREETER, true, &host))?;
    assert_eq!(
        (chosen.id.as_str(), chosen.version.as_str(), chosen.on),
        (GREETER, "1.0.0", true)
    );
    assert_eq!(chosen.permissions, strings(GREETER_PERMISSIONS));
    assert!(gate(false, Some(READER))?.serves(GREETER));
    assert!(
        !gate(false, Some(OTHER))?.serves(GREETER),
        "one reader's choice is theirs"
    );
    assert_eq!(
        offered::<D, H, R>(&registries, OTHER, &host)?,
        [(GREETER.to_owned(), false)]
    );
    for plugin in [MINIMAL, NOBODY] {
        assert_eq!(
            refused(plugin, registries.choose(READER, plugin, true, &host))?,
            ("plugin_not_found", 404)
        );
    }
    held("disable", host.set_enabled(GREETER, false).await)?;
    empty("while disabled", &offered::<D, H, R>(&registries, READER, &host)?);
    host.close().await;
    Ok(())
}

pub async fn uninstalling_a_registry_plugin_keeps_choices_unless_its_data_goes<D, H, R>(
    bench: &Bench<D::Store>,
    reaching: impl Fn(Arc<D::Store>) -> R,
) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    H: Host<D>,
    R: Registries<D, Host = H>,
{
    let host = developing::<D, H>(bench).await?;
    let registries = reaching(Arc::clone(&bench.store));
    let registry = added::<D, R>(bench, &registries)?;
    installed::<D, H, R>(&registries, &registry.id, &host).await?;
    held("choose", registries.choose(READER, GREETER, true, &host))?;
    for (keep_data, kept) in [(true, true), (false, false)] {
        assert!(held("uninstall", host.uninstall(GREETER, keep_data).await)?);
        held("forget", registries.uninstalled(GREETER, !keep_data))?;
        assert!(
            held("gate", registries.gate(false, Some(OTHER)))?.serves(GREETER),
            "nothing is left to gate"
        );
        empty("after", &offered::<D, H, R>(&registries, READER, &host)?);
        installed::<D, H, R>(&registries, &registry.id, &host).await?;
        assert_eq!(
            offered::<D, H, R>(&registries, READER, &host)?,
            [(GREETER.to_owned(), kept)]
        );
    }
    host.close().await;
    Ok(())
}
