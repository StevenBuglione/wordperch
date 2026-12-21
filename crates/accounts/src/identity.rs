mod service;

use std::cmp::Ordering;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_core::utf16;
use wordperch_crypto::{Aead, aad};

use crate::permissions::{self, Stored};
use crate::{Error, Result};
use wordperch_accounts_api::identity::distinct;
pub use wordperch_accounts_api::identity::{
    CHECK_SECONDS, CONFIRMED_SECONDS, Change, Checked, Environment, GroupPermission, GroupPermissionInput,
    OidcSettings, PasswordChange, ProviderIdInput, SecretChange, ServerUri, Setup, endpoint, java_server_uri,
    primitive_content,
};

const ISSUER: &str = "oidc.issuer";
const CLIENT_ID: &str = "oidc.client_id";
const NAME: &str = "oidc.name";
const ROLE_CLAIM: &str = "oidc.role_claim";
const ADMIN_GROUPS: &str = "oidc.admin_groups";
const READER_GROUPS: &str = "oidc.reader_groups";
const PASSWORD: &str = "password_sign_in";
const CLIENT_SECRET: &str = "oidc.client_secret";
const MAX_GROUPS: usize = 50;
const MAX_LIBRARY_ID: usize = 256 + 19;

pub fn utf16_order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn utf16_sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort_by(|a, b| utf16_order(a, b));
    list
}

pub fn text(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT value FROM server_setting WHERE name=?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

fn list(db: &Connection, name: &str) -> Result<Vec<String>> {
    Ok(text(db, name)?
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default())
}

fn secret(db: &Connection, name: &str) -> Result<Option<Vec<u8>>> {
    Ok(db
        .query_row_cached("SELECT ciphertext FROM server_secret WHERE name=?", [name], |row| {
            Ok(crate::reader::column_bytes(row.get_ref(0)?))
        })
        .optional()?)
}

fn put(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![name, value],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Named<'a> {
    issuer: &'a str,
    client_id: &'a str,
    name: &'a str,
    role_claim: &'a str,
}

fn settings_of(
    env: &Environment,
    named: Named<'_>,
    secret: Option<String>,
    admins: Vec<String>,
    readers: Vec<String>,
) -> std::result::Result<OidcSettings, &'static str> {
    OidcSettings {
        issuer: utf16::trim(named.issuer).to_owned(),
        client_id: utf16::trim(named.client_id).to_owned(),
        client_secret: secret,
        name: utf16::trim(named.name).to_owned(),
        redirect_uri: format!("{}/api/v2/auth/oidc/callback", env.callback_base),
        scopes: vec!["openid".into(), "profile".into(), "email".into()],
        role_claim: utf16::trim(named.role_claim).to_owned(),
        reader_roles: readers,
        admin_roles: admins,
        allow_http: env.allow_http,
        check_seconds: CHECK_SECONDS,
        confirmed_seconds: CONFIRMED_SECONDS,
    }
    .checked()
}

fn open_secret(db: &Connection, key: Option<&Aead>) -> Result<std::result::Result<Option<String>, ()>> {
    let Some(sealed) = secret(db, CLIENT_SECRET)? else {
        return Ok(Ok(None));
    };
    let Some(key) = key else { return Ok(Err(())) };
    Ok(key
        .decrypt(&sealed, aad::OIDC_CLIENT_SECRET)
        .map(|plain| Some(String::from_utf8_lossy(&plain).into_owned()))
        .map_err(|_| ()))
}

pub fn provider(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<Option<OidcSettings>> {
    if let Some(settings) = &env.provider {
        return Ok(Some(settings.clone()));
    }
    let Some(issuer) = text(db, ISSUER)? else {
        return Ok(None);
    };
    let Ok(secret) = open_secret(db, key)? else {
        return Ok(None);
    };
    let client_id = text(db, CLIENT_ID)?.unwrap_or_default();
    let name = text(db, NAME)?.unwrap_or_else(|| "single sign-on".into());
    let role_claim = text(db, ROLE_CLAIM)?.unwrap_or_else(|| "groups".into());
    let named = Named {
        issuer: &issuer,
        client_id: &client_id,
        name: &name,
        role_claim: &role_claim,
    };
    Ok(settings_of(env, named, secret, list(db, ADMIN_GROUPS)?, list(db, READER_GROUPS)?).ok())
}

pub fn password_sign_in(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<bool> {
    Ok(env.password_forced || provider(db, env, key)?.is_none() || text(db, PASSWORD)?.as_deref() != Some("false"))
}

pub fn group_name(name: &str) -> bool {
    let name = utf16::trim(name);
    !name.is_empty() && utf16::utf16_len(name) <= 128 && !name.chars().any(utf16::is_iso_control)
}

pub fn groups(db: &Connection) -> Result<Vec<GroupPermission>> {
    let mut statement = db.prepare_cached(
        "SELECT group_name,libraries,download,upload,metadata,intelligence FROM oidc_group_permission ORDER BY group_name",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, i64>(2)? == 1,
            row.get::<_, i64>(3)? == 1,
            row.get::<_, i64>(4)? == 1,
            row.get::<_, i64>(5)? == 1,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (group, libraries, download, upload, metadata, intelligence) = row?;
        out.push(GroupPermission {
            group,
            libraries: libraries.map(|l| permissions::library_ids(&l)).transpose()?,
            download,
            upload,
            metadata,
            intelligence,
        });
    }
    Ok(out)
}

pub fn groups_valid(groups: &[GroupPermission]) -> bool {
    let names = distinct(groups.iter().map(|g| utf16::trim(&g.group).to_owned()));
    groups.len() <= MAX_GROUPS
        && names.len() == groups.len()
        && groups.iter().all(|g| {
            group_name(&g.group)
                && g.libraries.as_ref().is_none_or(|l| {
                    l.len() <= 1000
                        && l.iter().all(|id| {
                            !id.is_empty()
                                && utf16::utf16_len(id) <= MAX_LIBRARY_ID
                                && !id.chars().any(utf16::is_iso_control)
                        })
                })
        })
}

pub fn replace_groups(db: &Transaction<'_>, groups: &[GroupPermission], now: i64) -> Result<()> {
    db.execute("DELETE FROM oidc_group_permission", [])?;
    for g in groups {
        let libraries = g
            .libraries
            .as_ref()
            .map(|l| permissions::library_json(&utf16_sorted(distinct(l.iter().cloned()))));
        db.execute(
            "INSERT INTO oidc_group_permission VALUES(?,?,?,?,?,?,?)",
            params![
                utf16::trim(&g.group),
                libraries,
                i64::from(g.download),
                i64::from(g.upload),
                i64::from(g.metadata),
                i64::from(g.intelligence),
                now
            ],
        )?;
    }
    Ok(())
}

fn merged(mappings: &[GroupPermission], groups: &[String]) -> Option<Stored> {
    let matched: Vec<&GroupPermission> = mappings.iter().filter(|m| groups.contains(&m.group)).collect();
    if matched.is_empty() {
        return None;
    }
    let libraries = if matched.iter().any(|m| m.libraries.is_none()) {
        None
    } else {
        Some(utf16_sorted(distinct(
            matched.iter().flat_map(|m| m.libraries.iter().flatten().cloned()),
        )))
    };
    Some(Stored {
        libraries,
        download: matched.iter().any(|m| m.download),
        upload: matched.iter().any(|m| m.upload),
        metadata: matched.iter().any(|m| m.metadata),
        intelligence: matched.iter().any(|m| m.intelligence),
        daily_requests: None,
        monthly_requests: None,
    })
}

pub fn apply_groups(db: &Transaction<'_>, principal: &str, groups: &[String], now: i64) -> Result<()> {
    let mappings = self::groups(db)?;
    if mappings.is_empty() || permissions::set_by(db, principal)?.as_deref() == Some("owner") {
        return Ok(());
    }
    let current = permissions::read_stored(db, principal)?;
    let granted = merged(&mappings, groups).unwrap_or_default();
    permissions::write(
        db,
        principal,
        &Stored {
            daily_requests: current.daily_requests,
            monthly_requests: current.monthly_requests,
            ..granted
        },
        now,
        "groups",
    )
}

pub fn setup(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<Setup> {
    let settings = provider(db, env, key)?;
    let stored = text(db, ISSUER)?;
    let redirect = format!("{}/api/v2/auth/oidc/callback", env.callback_base);
    let logout = format!("{}/api/v2/auth/oidc/backchannel-logout", env.callback_base);
    let source = if env.provider.is_some() {
        Some("environment")
    } else if settings.is_some() || stored.is_some() {
        Some("admin")
    } else {
        None
    };
    Ok(Setup {
        source,
        issuer: settings.as_ref().map(|s| s.issuer.clone()).or(stored),
        client_id: match &settings {
            Some(s) => Some(s.client_id.clone()),
            None => text(db, CLIENT_ID)?,
        },
        name: match &settings {
            Some(s) => Some(s.name.clone()),
            None => text(db, NAME)?,
        },
        has_secret: settings.as_ref().is_some_and(|s| s.client_secret.is_some())
            || (env.provider.is_none() && secret(db, CLIENT_SECRET)?.is_some()),
        role_claim: match &settings {
            Some(s) => s.role_claim.clone(),
            None => text(db, ROLE_CLAIM)?.unwrap_or_else(|| "groups".into()),
        },
        admin_groups: match &settings {
            Some(s) => utf16_sorted(s.admin_roles.clone()),
            None => list(db, ADMIN_GROUPS)?,
        },
        reader_groups: match &settings {
            Some(s) => utf16_sorted(s.reader_roles.clone()),
            None => list(db, READER_GROUPS)?,
        },
        redirect_uri: settings.as_ref().map_or(redirect, |s| s.redirect_uri.clone()),
        logout_uri: settings.as_ref().map_or(logout, OidcSettings::logout_uri),
        password_sign_in: password_sign_in(db, env, key)?,
        password_sign_in_forced: env.password_forced,
        groups: groups(db)?,
    })
}

pub fn check(
    db: &Connection,
    env: &Environment,
    key: Option<&Aead>,
    change: Change,
) -> Result<std::result::Result<Checked, &'static str>> {
    if env.provider.is_some() {
        return Ok(Err("oidc_managed_by_environment"));
    }
    if [&change.admin_groups, &change.reader_groups]
        .iter()
        .any(|list| list.len() > MAX_GROUPS || list.iter().any(|g| !group_name(g)))
    {
        return Ok(Err("oidc_misconfigured"));
    }
    let (secret, kind) = match change.client_secret {
        None => match open_secret(db, key)? {
            Ok(secret) => (secret, SecretChange::Keep),
            Err(()) => return Ok(Err("oidc_secret_unavailable")),
        },
        Some(s) if s.is_empty() => (None, SecretChange::Remove),
        Some(s) if utf16::utf16_len(&s) > 512 || s.chars().any(utf16::is_iso_control) => {
            return Ok(Err("oidc_misconfigured"));
        }
        Some(s) => (Some(utf16::trim(&s).to_owned()), SecretChange::Set),
    };
    let named = Named {
        issuer: &change.issuer,
        client_id: &change.client_id,
        name: &change.name,
        role_claim: &change.role_claim,
    };
    let Ok(settings) = settings_of(
        env,
        named,
        secret,
        change.admin_groups.clone(),
        change.reader_groups.clone(),
    ) else {
        return Ok(Err("oidc_misconfigured"));
    };
    Ok(Ok(Checked {
        settings,
        secret: kind,
        admin_groups: change.admin_groups,
        reader_groups: change.reader_groups,
    }))
}

pub fn save(db: &Transaction<'_>, checked: &Checked, sealed: Option<&[u8]>, now: i64) -> Result<()> {
    let s = &checked.settings;
    put(db, ISSUER, &s.issuer)?;
    put(db, CLIENT_ID, &s.client_id)?;
    put(db, NAME, &s.name)?;
    put(db, ROLE_CLAIM, &s.role_claim)?;
    let json = |list: &[String]| {
        serde_json::to_string(&list.iter().map(|g| utf16::trim(g)).collect::<Vec<_>>())
            .map_err(|_| Error::Internal("could not write the groups"))
    };
    put(db, ADMIN_GROUPS, &json(&checked.admin_groups)?)?;
    put(db, READER_GROUPS, &json(&checked.reader_groups)?)?;
    match (sealed, &checked.secret) {
        (Some(sealed), _) => {
            db.execute(
                "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES(?,?,?) ON CONFLICT(name) DO UPDATE SET ciphertext=excluded.ciphertext,updated_at=excluded.updated_at",
                params![CLIENT_SECRET, sealed, now],
            )?;
        }
        (None, SecretChange::Keep) => {}
        (None, _) => {
            db.execute("DELETE FROM server_secret WHERE name=?", [CLIENT_SECRET])?;
        }
    }
    Ok(())
}

pub fn remove(db: &Transaction<'_>, env: &Environment) -> Result<std::result::Result<(), &'static str>> {
    if env.provider.is_some() {
        return Ok(Err("oidc_managed_by_environment"));
    }
    if !env.password_forced && text(db, PASSWORD)?.as_deref() == Some("false") {
        return Ok(Err("password_sign_in_required"));
    }
    for name in [ISSUER, CLIENT_ID, NAME, ROLE_CLAIM, ADMIN_GROUPS, READER_GROUPS] {
        db.execute("DELETE FROM server_setting WHERE name=?", [name])?;
    }
    db.execute("DELETE FROM server_secret WHERE name=?", [CLIENT_SECRET])?;
    Ok(Ok(()))
}

pub fn set_password_sign_in(
    db: &Transaction<'_>,
    env: &Environment,
    key: Option<&Aead>,
    on: bool,
) -> Result<std::result::Result<(), &'static str>> {
    if !on && provider(db, env, key)?.is_none() {
        return Ok(Err("oidc_required"));
    }
    put(db, PASSWORD, if on { "true" } else { "false" })?;
    Ok(Ok(()))
}

pub fn normal_email(raw: &str) -> Option<String> {
    let email = utf16::trim(raw).to_lowercase();
    let length = utf16::utf16_len(&email);
    let (local, domain) = email.split_once('@')?;
    ((3..=254).contains(&length)
        && !email
            .chars()
            .any(|c| utf16::is_whitespace(c) || utf16::is_iso_control(c))
        && !domain.contains('@')
        && !local.is_empty()
        && domain.contains('.')
        && !email.ends_with('.'))
    .then_some(email)
}

pub fn reader_for_email(db: &Connection, email: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT principal_id FROM reader_sign_in_email WHERE email=?",
            [email],
            |row| row.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_follow_java_uri() {
        assert!(endpoint("https://id.example.test/realms/home", false));
        assert!(endpoint("http://127.0.0.1:8080", false));
        assert!(endpoint("http://localhost/x", false));
        assert!(endpoint("http://[::1]:9/x", false));
        assert!(!endpoint("http://id.example.test", false));
        assert!(endpoint("http://id.example.test", true));
        assert!(!endpoint("ftp://provider.invalid", true));
        assert!(
            !endpoint("HTTPS://id.example.test", false),
            "Java compares the scheme as written"
        );
        assert!(!endpoint("https://user@id.example.test", false));
        assert!(!endpoint("https://id.example.test/#x", false));
        assert!(!endpoint("https://id.example.test/a b", false));
        assert!(
            !endpoint("https://my_host.example", false),
            "a registry authority has no host"
        );
        assert!(!endpoint("https://id.example.123", false));
        assert!(!endpoint("https:///path", false));
        assert!(!endpoint("https://id.example.test:x", false));
        assert!(endpoint("https://id.example.test:", false));
        assert!(!endpoint("http://LOCALHOST", false), "Java's host keeps its case");
    }

    #[test]
    fn emails_are_trimmed_lowered_and_checked() {
        assert_eq!(
            normal_email(" Reader@Example.TEST ").as_deref(),
            Some("reader@example.test")
        );
        assert_eq!(normal_email("a@b"), None);
        assert_eq!(normal_email("a@@b.c"), None);
        assert_eq!(normal_email("a@b.c."), None);
        assert_eq!(normal_email("@b.c"), None);
        assert_eq!(normal_email("a b@c.d"), None);
    }

    #[test]
    fn sorting_is_utf16() {
        let sorted = utf16_sorted(vec!["\u{FF21}".into(), "😀".into(), "b".into()]);
        assert_eq!(sorted, vec!["b", "😀", "\u{FF21}"]);
    }
}
