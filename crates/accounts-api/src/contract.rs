pub mod devices;
pub mod oidc;
pub mod permissions;
pub mod sessions;

use std::fmt::Debug;

use crate::oidc::Identity;

const SOURCE: &str = "source";
const ELSEWHERE: &str = "elsewhere";
const ORIGIN: &str = "https://library.invalid";
const READER: &str = "reader";
const OTHER: &str = "other";
const INACTIVE: &str = "inactive";
const OWNER: &str = "Owner";
const ISSUER: &str = "https://id.example.test";
const SUBJECT: &str = "subject-ada";
const EMAIL: &str = "ada@example.test";
const SIGN_IN: &str = "sign-in";
const NOW: i64 = 1_000_000;
const DAY: i64 = 86_400;
const CHECK: i64 = 900;
const CONFIRMED: i64 = 3_600;

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn refused<T: Debug, E: Debug>(step: &str, result: Result<T, E>, code: &str) -> Result<(), String> {
    match result {
        Ok(value) => Err(format!("{step} was accepted: {value:?}")),
        Err(error) => {
            assert!(format!("{error:?}").contains(code), "{step}: {error:?}");
            Ok(())
        }
    }
}

fn some<T>(step: &str, value: Option<T>) -> Result<T, String> {
    value.ok_or_else(|| format!("{step}: nothing came back"))
}

fn identity(subject: &str, email: Option<&str>, groups: &[&str]) -> Identity {
    Identity {
        issuer: ISSUER.to_owned(),
        subject: subject.to_owned(),
        role: None,
        sid: Some("sid-1".to_owned()),
        refresh_token: None,
        email: email.map(str::to_owned),
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
    }
}

#[macro_export]
macro_rules! accounts_contract {
    (@check $db:ty, $accounts:ty, $fresh:expr, $begin:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let mut db = $fresh;
            let tx = ($begin)(&mut db);
            $crate::contract::$module::$name::<$db, $accounts>(&tx).unwrap();
        }
    };
    ($db:ty, $accounts:ty, $fresh:expr, $begin:expr) => {
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_reader_session_grants_its_reader_until_sign_out);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_key_grant_has_no_session_digest);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_key_is_created_used_and_revoked);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::an_invitation_needs_an_owner_session);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::the_owner_lists_readers_and_their_sign_in_emails);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::permissions_come_from_groups_until_the_owner_sets_them);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::a_vault_secret_is_replaced_only_from_the_expected_value);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_pending_sign_in_is_taken_once_with_its_binding);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_provider_identity_links_to_one_reader);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_provider_logout_ends_its_sign_ins);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_due_sign_in_is_confirmed_or_rejected);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::provider_settings_round_trip_through_check_and_save);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            devices::a_device_is_listed_renamed_and_signed_out_by_its_reader);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            devices::only_the_linked_reader_can_ask_a_trusted_device);
    };
}
