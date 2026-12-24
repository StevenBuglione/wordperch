pub mod host;
pub mod registry;
pub mod running;
pub mod values;
pub mod views;

use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::Arc;

use wordperch_contract::types::PluginInfo;
use wordperch_core::db::Db;

use crate::folders::Lent;
use crate::host::{Host, HostError};

pub const READER: &str = "reader";
pub const OTHER: &str = "other";
pub const GREETER: &str = "fixture.greeter";
pub const MINIMAL: &str = "fixture.minimal";
pub const VIEWS: &str = "fixture.views";
pub const GREETER_PERMISSIONS: &[&str] = &["storage"];

#[derive(Debug, Clone)]
pub struct Packages {
    pub greeter: Arc<[u8]>,
    pub greeter_upgrade: Arc<[u8]>,
    pub minimal: Arc<[u8]>,
    pub views: Arc<[u8]>,
}

#[derive(Debug, Clone)]
pub struct Published {
    pub url: String,
    pub key: String,
}

#[derive(Debug)]
pub struct Bench<S> {
    pub store: Arc<S>,
    pub folder: PathBuf,
    pub packages: Packages,
    pub registry: Published,
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn some<T>(step: &str, value: Option<T>) -> Result<T, String> {
    value.ok_or_else(|| format!("{step}: nothing came back"))
}

fn invalid<T: Debug, F: Debug>(step: &str, result: Result<T, HostError<F>>) -> Result<String, String> {
    match result {
        Err(HostError::Invalid(reason)) => Ok(reason),
        other => Err(format!("{step}: {other:?}")),
    }
}

fn not_found<T: Debug, F: Debug>(step: &str, result: &Result<T, HostError<F>>) {
    assert!(matches!(result, Err(HostError::NotFound)), "{step}: {result:?}");
}

fn empty<T: Debug>(step: &str, items: &[T]) {
    assert_eq!(items.len(), 0, "{step}: {items:?}");
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn opened<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<H, String>
where
    D::Failure: Debug,
{
    let services = held("services", H::services(Arc::clone(&bench.store), None, Lent::default()))?;
    held("open", H::open(bench.folder.clone(), services))
}

async fn developing<D: Db, H: Host<D>>(bench: &Bench<D::Store>) -> Result<H, String>
where
    D::Failure: Debug,
{
    let host = opened::<D, H>(bench)?;
    held("allow developer plugins", host.set_developer(true).await)?;
    Ok(host)
}

async fn approved<D: Db, H: Host<D>>(
    host: &H,
    bytes: &Arc<[u8]>,
    id: &str,
    permissions: &[&str],
) -> Result<PluginInfo, String>
where
    D::Failure: Debug,
{
    let installed = held("install", host.install(Arc::clone(bytes)).await)?;
    assert_eq!(installed.id, id, "install");
    held("approve", host.approve(id, &strings(permissions)).await)
}

#[macro_export]
macro_rules! plugins_contract {
    (@value $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            $crate::contract::$module::$name().unwrap();
        }
    };
    (@host $db:ty, $host:ty, $fresh:expr, $module:ident :: $name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            let (_keep, bench) = $fresh;
            $crate::contract::$module::$name::<$db, $host>(&bench).await.unwrap();
        }
    };
    (@registry $db:ty, $host:ty, $registries:ty, $fresh:expr, $reaching:expr, $module:ident :: $name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            let (_keep, bench) = $fresh;
            $crate::contract::$module::$name::<$db, $host, $registries>(&bench, $reaching).await.unwrap();
        }
    };
    ($db:ty, $host:ty, $registries:ty, $fresh:expr, $reaching:expr) => {
        $crate::plugins_contract!(@value values::storage_prefixes_keep_each_reader_apart);
        $crate::plugins_contract!(@value values::a_gate_serves_what_the_owner_and_the_reader_chose);
        $crate::plugins_contract!(@value values::call_limits_and_errors_read_as_promised);
        $crate::plugins_contract!(@value views::trees_round_trip_and_keep_within_the_limits);
        $crate::plugins_contract!(@value views::trees_past_the_limits_are_judged);
        $crate::plugins_contract!(@value views::interactive_parts_name_declared_actions);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::an_empty_folder_holds_no_plugins);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::inspecting_reads_a_package_without_installing_it);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::plugins_wordperch_has_not_reviewed_run_only_in_developer_mode);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::turning_developer_plugins_off_stops_them_and_keeps_their_data);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::a_plugin_asking_for_permissions_waits_for_approval);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::a_plugin_asking_for_nothing_still_waits_for_the_owner);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::disabling_stops_a_plugin_and_enabling_starts_it);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::settings_a_plugin_does_not_declare_are_refused);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::an_upgrade_keeps_the_grant_and_the_data);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::uninstalling_keeps_or_deletes_the_data);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            host::a_new_host_on_the_same_folder_finds_its_plugins);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            running::an_endpoint_answers_with_its_parameters_and_storage);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            running::a_call_past_its_limit_times_out);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            running::views_render_and_act_for_each_caller);
        $crate::plugins_contract!(@host $db, $host, $fresh,
            running::lookups_and_assistants_a_plugin_lacks_answer_emptily);
        $crate::plugins_contract!(@registry $db, $host, $registries, $fresh, $reaching,
            registry::registries_are_checked_added_and_removed);
        $crate::plugins_contract!(@registry $db, $host, $registries, $fresh, $reaching,
            registry::a_listed_plugin_installs_through_the_host);
        $crate::plugins_contract!(@registry $db, $host, $registries, $fresh, $reaching,
            registry::an_install_must_match_its_listing);
        $crate::plugins_contract!(@registry $db, $host, $registries, $fresh, $reaching,
            registry::readers_choose_registry_plugins_and_the_gate_follows);
        $crate::plugins_contract!(@registry $db, $host, $registries, $fresh, $reaching,
            registry::uninstalling_a_registry_plugin_keeps_choices_unless_its_data_goes);
    };
}
