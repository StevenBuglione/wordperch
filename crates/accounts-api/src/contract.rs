pub mod devices;
pub mod oidc;
pub mod permissions;
pub mod sessions;

use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::oidc::Identity;
use crate::outside::{Linking, Opening, OutsideIdentity};
use crate::owner::{Claim, Owner, Stay};

const SOURCE: &str = "source";
const ELSEWHERE: &str = "elsewhere";
const ORIGIN: &str = "https://library.invalid";
const READER: &str = "reader";
const OTHER: &str = "other";
const UNFINISHED: &str = "unfinished";
const OWNER: &str = "Owner";
const ISSUER: &str = "https://id.example.test";
const SUBJECT: &str = "subject-ada";
pub const CODE: &str = "ccccccccccccccccccccccccccccccccccccccccccc";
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

fn identity(subject: &str, groups: &[&str]) -> Identity {
    Identity {
        issuer: ISSUER.to_owned(),
        subject: subject.to_owned(),
        role: None,
        sid: Some("sid-1".to_owned()),
        refresh_token: None,
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
    }
}

fn reader_session<D, A>(tx: &D::Tx<'_>, reader: &str) -> Result<String, String>
where
    D: Db,
    D::Failure: Debug,
    A: OutsideIdentity<D>,
{
    let who = Identity {
        issuer: "https://sessions.example.test".to_owned(),
        ..identity(reader, &[])
    };
    let linked = held("link", <A as OutsideIdentity<D>>::link(tx, reader, &who, "reader", NOW))?;
    assert_eq!(linked, Linking::Linked);
    match held("open", <A as OutsideIdentity<D>>::open(tx, &who, "reader", NOW))? {
        Opening::Opened { principal, token } => {
            assert_eq!(principal, reader);
            Ok(token)
        }
        other @ (Opening::NotLinked | Opening::AccountNeeded) => Err(format!("no session: {other:?}")),
    }
}

fn owner_session<D, A>(tx: &D::Tx<'_>) -> Result<String, String>
where
    D: Db,
    D::Failure: Debug,
    A: Owner<D>,
{
    match held("claim", <A as Owner<D>>::claim(tx, CODE, OWNER, Stay::Brief, NOW))? {
        Claim::Success(session) => Ok(session),
        other @ (Claim::Invalid | Claim::Unavailable | Claim::RateLimited) => Err(format!("no owner: {other:?}")),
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
            sessions::work_without_a_session_opens_only_a_current_readers_libraries);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_key_grant_has_no_session_digest);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_key_is_created_used_and_revoked);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::an_invitation_needs_an_owner_session);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            sessions::a_person_is_known_by_their_session_until_it_ends);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::the_owner_lists_every_reader);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::permissions_come_from_groups_until_the_owner_sets_them);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            permissions::a_vault_secret_is_replaced_only_from_the_expected_value);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_pending_sign_in_is_taken_once_with_its_binding);
        $crate::accounts_contract!(@check $db, $accounts, $fresh, $begin,
            oidc::a_provider_identity_opens_only_the_account_it_was_linked_to);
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
