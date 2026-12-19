pub mod automations;
pub mod deliveries;
pub mod push;
pub mod targets;

use std::fmt::Debug;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use serde_json::{Map, Value};

use crate::automations::{Input, Options, Record};

const READER: &str = "reader";
const OTHER: &str = "other";
const KEEPER: &str = "keeper";
const FEED: &str = "feed";
const QUIET: &str = "quiet";
const FINISHED_EVENT: &str = "event-finished";
const HIGHLIGHT_EVENT: &str = "event-highlight";
const SESSION: &[u8] = &[10, 10];
const LAST_READ: i64 = 1_772_366_300;
const NOW: i64 = 1_772_366_400;
const DAY: i64 = 86_400;

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{step}: {error:?}"),
    }
}

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn refused<T: Debug, E: Debug>(step: &str, result: Result<T, E>, code: &str) {
    match result {
        Ok(value) => panic!("{step} was accepted: {value:?}"),
        Err(error) => assert!(format!("{error:?}").contains(code), "{step}: {error:?}"),
    }
}

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn some<T>(step: &str, value: Option<T>) -> T {
    match value {
        Some(value) => value,
        None => panic!("{step}: nothing came back"),
    }
}

fn empty<T: Debug>(step: &str, items: &[T]) {
    assert!(items.is_empty(), "{step}: {items:?}");
}

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn ready<F: Future>(step: &str, future: F) -> F::Output {
    let mut future = pin!(future);
    match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("{step}: did not finish without waiting"),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

fn options(exports: bool, allow_private: bool) -> Options {
    Options {
        export_root: exports.then(|| "/srv/wordperch/exports".into()),
        allow_private,
        readwise: "https://readwise.invalid/".to_owned(),
    }
}

fn input(target: &str, label: &str, events: &[&str]) -> Input {
    Input {
        target: target.to_owned(),
        label: label.to_owned(),
        events: strings(events),
        url: None,
        folder: None,
        token: None,
        plugin: None,
        hook: None,
    }
}

fn record(principal: &str, target: &str, events: &[&str], config: &[(&str, &str)]) -> Record {
    let mut settings = Map::new();
    for (key, value) in config {
        settings.insert((*key).to_owned(), Value::String((*value).to_owned()));
    }
    Record {
        id: format!("{target}-record"),
        principal: principal.to_owned(),
        target: target.to_owned(),
        label: "Synthetic".to_owned(),
        events: strings(events),
        config: settings,
        paused: false,
    }
}

#[macro_export]
macro_rules! notify_contract {
    (@check $db:ty, $notify:ty, $fresh:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let db = $fresh;
            $crate::contract::$module::$name::<$db, $notify>(&db);
        }
    };
    ($db:ty, $notify:ty, $fresh:expr) => {
        $crate::notify_contract!(@check $db, $notify, $fresh,
            push::a_device_is_saved_listed_and_removed_by_its_reader);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            push::a_device_is_refused_until_it_is_valid);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            push::devices_keep_their_marks_until_they_fail_or_lose_their_sign_in);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            push::news_is_due_when_the_reader_is_away_and_routed_to_the_device);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            automations::an_automation_is_created_changed_listed_and_deleted);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            automations::an_automation_is_refused_until_it_is_valid);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            automations::secrets_are_sealed_for_their_automation_and_the_push_key_is_kept);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            deliveries::a_delivery_backs_off_in_order_then_gives_up);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            deliveries::a_failed_delivery_is_retried_skipped_and_dropped_with_its_automation);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            targets::built_in_targets_follow_the_servers_options);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            targets::the_push_sender_needs_an_https_relay_and_its_secret);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            targets::plugin_hooks_are_offered_to_readers_who_chose_them);
        $crate::notify_contract!(@check $db, $notify, $fresh,
            targets::markdown_exports_take_the_notes_their_automation_chose);
    };
}
