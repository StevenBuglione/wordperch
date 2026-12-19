use std::path::Path;

use wordperch_library_provider_api::AgeLimit;

use super::upstream::{Reply, Upstream};
use super::{CREATED, KEY, client, failed, held, keyed};
use crate::client::Client;
use crate::setup::Installation;
use crate::{Account, VERSION};

fn account(id: i32, name: &str, version: &str, roles: &str) -> Reply {
    Reply::json(&format!(
        r#"{{"id":{id},"username":"{name}","kavitaVersion":"{version}","createdUtc":"{CREATED}","roles":{roles},
            "ageRestriction":{{"ageRating":12,"includeUnknowns":false}}}}"#
    ))
}

fn untrusted<K: Client>(step: &str, ca: &Path) {
    let made = K::new("https://kavita.invalid", Some(ca));
    assert!(made.is_err(), "{step} was trusted: {made:?}");
}

pub fn a_client_refuses_a_certificate_bundle_it_cannot_trust<K: Client>(folder: &Path) -> Result<(), String> {
    untrusted::<K>("a missing bundle", &folder.join("missing.pem"));
    let empty = folder.join("empty.pem");
    held("an empty bundle", std::fs::write(&empty, b""))?;
    untrusted::<K>("an empty bundle", &empty);
    let garbage = folder.join("garbage.pem");
    held(
        "a bundle without certificates",
        std::fs::write(&garbage, b"not a certificate\n"),
    )?;
    untrusted::<K>("a bundle without certificates", &garbage);
    let broken = folder.join("broken.pem");
    let pem = b"-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n";
    held("a broken certificate", std::fs::write(&broken, pem))?;
    untrusted::<K>("a broken certificate", &broken);
    let huge = folder.join("huge.pem");
    held("an oversized bundle", std::fs::write(&huge, vec![b'A'; 65_537]))?;
    untrusted::<K>("an oversized bundle", &huge);
    held("the system roots", K::new("https://kavita.invalid", None))?;
    Ok(())
}

pub async fn an_account_is_read_with_its_key_and_checked_for_its_version<K: Client>() -> Result<(), String> {
    let version = format!("v{VERSION}");
    let upstream = Upstream::start(&[("Account", account(7, "Ada", &version, r#"["Download"]"#))])?;
    let kavita: K = client(&upstream)?;
    let read = held("account", kavita.account(KEY).await)?;
    let expected = Account {
        id: "7".to_owned(),
        name: "Ada".to_owned(),
        created: CREATED.to_owned(),
    };
    assert_eq!(read, expected);
    let linked = held("linked", kavita.linked(KEY).await)?;
    assert_eq!((linked.id.as_str(), linked.name.as_str()), ("7", "Ada"));
    assert_eq!(linked.created_at, CREATED);
    assert!(linked.can_download, "a Download role may download");
    let limit = AgeLimit {
        rating: 12,
        include_unrated: false,
    };
    assert_eq!(linked.age_limit, Some(limit));
    let installation = held("installation", kavita.installation(KEY).await)?;
    let reader = Installation {
        install_id: None,
        version: version.clone(),
        administrator: false,
    };
    assert_eq!(installation, reader);
    keyed(&upstream);
    assert!(
        upstream.seen().iter().all(|r| r.method == "GET"),
        "{:?}",
        upstream.seen()
    );

    let owner = Upstream::start(&[
        ("Account", account(1, "Owner", &version, r#"["Admin"]"#)),
        (
            "Server/server-info-slim",
            Reply::json(r#"{"installId":"install-0001"}"#),
        ),
    ])?;
    let installation = held("owner installation", client::<K>(&owner)?.installation(KEY).await)?;
    assert_eq!(installation.install_id.as_deref(), Some("install-0001"));
    assert!(installation.administrator, "an Admin role administers");
    assert!(held("owner linked", client::<K>(&owner)?.linked(KEY).await)?.can_download);

    let old = Upstream::start(&[("Account", account(7, "Ada", "v0.8.0", "[]"))])?;
    failed(
        "an older Kavita",
        client::<K>(&old)?.account(KEY).await,
        "upstream_version",
    )?;
    failed(
        "an older Kavita",
        client::<K>(&old)?.linked(KEY).await,
        "upstream_version",
    )?;
    let nameless = Upstream::start(&[("Account", account(7, " ", &version, "[]"))])?;
    failed(
        "a nameless account",
        client::<K>(&nameless)?.account(KEY).await,
        "upstream_contract",
    )?;
    let unnumbered = Upstream::start(&[("Account", account(0, "Ada", &version, "[]"))])?;
    failed(
        "an account without an id",
        client::<K>(&unnumbered)?.account(KEY).await,
        "upstream_contract",
    )?;
    Ok(())
}

pub async fn a_login_trades_a_password_for_a_key<K: Client>() -> Result<(), String> {
    let upstream = Upstream::start(&[("Account/login", Reply::json(r#"{"apiKey":"synthetic-key-0002"}"#))])?;
    let key = held("login", client::<K>(&upstream)?.login("ada", "correct horse").await)?;
    assert_eq!(key, "synthetic-key-0002");
    let seen = upstream.seen();
    let [request] = seen.as_slice() else {
        return Err(format!("one login request, not {seen:?}"));
    };
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("POST", "/api/Account/login")
    );
    assert!(request.body.contains(r#""username":"ada""#), "{request:?}");
    assert!(request.body.contains(r#""password":"correct horse""#), "{request:?}");
    assert_eq!(request.key, None, "a login carries no key");

    let refused = Upstream::start(&[("Account/login", Reply::status(401))])?;
    let result = client::<K>(&refused)?.login("ada", "wrong").await;
    failed("a wrong password", result, "upstream_credentials_rejected")?;
    for (step, answer) in [
        ("a key Kavita cannot issue", r#"{"apiKey":"short"}"#),
        ("a login without a key", "{}"),
        ("a login that is not an object", "[]"),
    ] {
        let upstream = Upstream::start(&[("Account/login", Reply::json(answer))])?;
        failed(
            step,
            client::<K>(&upstream)?.login("ada", "pw").await,
            "upstream_contract",
        )?;
    }
    Ok(())
}
