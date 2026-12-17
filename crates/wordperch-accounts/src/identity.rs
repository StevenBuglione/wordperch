//! The owner's identity provider, password sign-in and group permissions (Kotlin `auth/IdentitySetup.kt` and the
//! settings half of `auth/OpenIdConnect.kt`).
//!
//! The provider comes from the server's environment when `WORDPERCH_OIDC_ISSUER` is set, and otherwise from the
//! owner's choice in Admin, kept in `server_setting` (`oidc.*`) with its client secret sealed by the installation key
//! in `server_secret`. Nothing here is cached: every call reads the rows again, so a change made by either server
//! applies at once. Kotlin caches what it built, so Rust asks it to drop that after every change (`identity` scope of
//! `POST /internal/invalidate`).
//!
//! The installation key is passed as `key`: the key when Kotlin serves a library (its `setup.active`, which is what
//! seals and opens secrets there), `None` otherwise. A kept client secret can't be opened without it, and then no
//! owner-set provider is in use, as in Kotlin.

use std::cmp::Ordering;
use std::fmt;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_crypto::{Aead, aad};
use wordperch_domain::kotlin;

use crate::permissions::{self, Stored};
use crate::{Error, Result};

const ISSUER: &str = "oidc.issuer";
const CLIENT_ID: &str = "oidc.client_id";
const NAME: &str = "oidc.name";
const ROLE_CLAIM: &str = "oidc.role_claim";
const ADMIN_GROUPS: &str = "oidc.admin_groups";
const READER_GROUPS: &str = "oidc.reader_groups";
const PASSWORD: &str = "password_sign_in";
const CLIENT_SECRET: &str = "oidc.client_secret";
/// The most groups a mapping or a role list may name.
const MAX_GROUPS: usize = 50;
/// Kotlin's `LibraryIds.MAX`: the longest qualified library ID.
const MAX_LIBRARY_ID: usize = 256 + 19;

/// Kotlin's `String.compareTo`: UTF-16 code units, which is how its `sorted()` orders text.
pub fn utf16_order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn kotlin_sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort_by(|a, b| utf16_order(a, b));
    list
}

/// Kotlin's `distinct()`: the first of each value, in order.
fn distinct(list: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// Kotlin's `isBlank()`.
fn blank(text: &str) -> bool {
    text.chars().all(kotlin::is_whitespace)
}

/// A provider WordPerch signs readers in with (Kotlin's `OidcSettings`), checked as Kotlin's constructor checks it.
#[derive(Clone, PartialEq, Eq)]
pub struct OidcSettings {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    /// What the sign-in button calls the provider.
    pub name: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    /// A claim name, or a dotted path into nested claims.
    pub role_claim: String,
    /// Kotlin's sets, as lists in their first-seen order without repeats.
    pub reader_roles: Vec<String>,
    pub admin_roles: Vec<String>,
    /// Plain HTTP to the provider (`WORDPERCH_ALLOW_PRIVATE_HTTP`); loopback is always allowed.
    pub allow_http: bool,
    /// How often each sign-in's refresh token is used to ask whether the account still has access.
    pub check_seconds: i64,
    /// How long a sign-in lasts after the provider last confirmed it.
    pub confirmed_seconds: i64,
}

impl fmt::Debug for OidcSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OidcSettings(issuer={}, clientId={}, name={})",
            self.issuer, self.client_id, self.name
        )
    }
}

/// A sign-in lasts this long after the provider last confirmed it, unless the environment says otherwise.
pub const CONFIRMED_SECONDS: i64 = 12 * 3600;
/// Sign-ins are checked this often, unless the environment says otherwise.
pub const CHECK_SECONDS: i64 = 15 * 60;

impl OidcSettings {
    /// Checks every field as Kotlin's `OidcSettings` init block does; the error is the message Kotlin would give.
    #[expect(clippy::too_many_arguments, reason = "Kotlin's constructor, field for field")]
    pub fn new(
        issuer: String,
        client_id: String,
        client_secret: Option<String>,
        name: String,
        redirect_uri: String,
        scopes: Vec<String>,
        role_claim: String,
        reader_roles: Vec<String>,
        admin_roles: Vec<String>,
        allow_http: bool,
        check_seconds: i64,
        confirmed_seconds: i64,
    ) -> std::result::Result<Self, &'static str> {
        if blank(&client_id) || kotlin::utf16_len(&client_id) > 256 {
            return Err("Set WORDPERCH_OIDC_CLIENT_ID.");
        }
        if blank(&name) || kotlin::utf16_len(&name) > 40 || name.chars().any(kotlin::is_iso_control) {
            return Err("Name the provider in 1 to 40 characters.");
        }
        let scope_char = |b: u8| b == 0x21 || (0x23..=0x5B).contains(&b) || (0x5D..=0x7E).contains(&b);
        if !scopes.iter().any(|s| s == "openid") || !scopes.iter().all(|s| !s.is_empty() && s.bytes().all(scope_char)) {
            return Err("Ask for the openid scope.");
        }
        let claim_char = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'/' | b'.' | b'-');
        if role_claim.is_empty() || role_claim.len() > 128 || !role_claim.bytes().all(claim_char) {
            return Err("Name the role claim with letters, digits and dots.");
        }
        if !endpoint(&issuer, allow_http) || !endpoint(&redirect_uri, true) {
            return Err("oidc_misconfigured");
        }
        if !(60..=86_400).contains(&check_seconds) {
            return Err("Check sign-ins every 1 to 1440 minutes.");
        }
        if !(600..=30 * 86_400).contains(&confirmed_seconds) || confirmed_seconds < 2 * check_seconds {
            return Err("Let a sign-in last 10 minutes to 30 days, and at least twice the check interval.");
        }
        Ok(Self {
            issuer,
            client_id,
            client_secret,
            name,
            redirect_uri,
            scopes,
            role_claim,
            reader_roles: distinct(reader_roles),
            admin_roles: distinct(admin_roles),
            allow_http,
            check_seconds,
            confirmed_seconds,
        })
    }

    /// Where the provider sends back-channel logouts, as the owner's setup page shows it.
    fn logout_uri(&self) -> String {
        self.redirect_uri.replace("/callback", "/backchannel-logout")
    }
}

/// Whether `value` is an address Kotlin's `requireEndpoint` accepts: `java.net.URI` finds a server host in it, it has
/// no user information or fragment, and it is HTTPS, or HTTP to loopback or with `allow_http`.
pub fn endpoint(value: &str, allow_http: bool) -> bool {
    let Some((scheme, host)) = java_uri_host(value) else {
        return false;
    };
    scheme == "https" || (scheme == "http" && (allow_http || matches!(host, "localhost" | "127.0.0.1" | "[::1]")))
}

/// `java.net.URI`'s scheme and server host for an absolute hierarchical address with an authority, or `None` when
/// Java would refuse it, find no server host, or find user information or a fragment.
fn java_uri_host(value: &str) -> Option<(&str, &str)> {
    java_server_uri(value).map(|uri| (uri.scheme, uri.host))
}

/// The parts `java.net.URI` finds in an absolute hierarchical address with a server authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerUri<'a> {
    pub scheme: &'a str,
    /// The host as written: a name, an IPv4 address or a bracketed IPv6 one.
    pub host: &'a str,
    /// The digits after `:`, possibly none, or `None` without a `:`.
    pub port: Option<&'a str>,
    /// The raw path, query and all that follows the authority.
    pub rest: &'a str,
}

/// [`ServerUri`] for `value`, or `None` when Java would refuse it, find no server host, or find user information or
/// a fragment.
pub fn java_server_uri(value: &str) -> Option<ServerUri<'_>> {
    let bytes = value.as_bytes();
    // Every character must be one java.net.URI allows somewhere; brackets only around an IPv6 host (checked below).
    let mut i = 0;
    for (index, c) in value.char_indices() {
        if index < i {
            continue;
        }
        let ok = if c.is_ascii() {
            c.is_ascii_alphanumeric()
                || "-_.!~*'();/?:@&=+$,#[]".contains(c)
                || (c == '%'
                    && bytes.get(index + 1).is_some_and(u8::is_ascii_hexdigit)
                    && bytes.get(index + 2).is_some_and(u8::is_ascii_hexdigit))
        } else {
            // Java's "other" characters: anything but controls and space separators.
            !kotlin::is_iso_control(c) && !c.is_whitespace() && !matches!(c, '\u{A0}' | '\u{2007}' | '\u{202F}')
        };
        if !ok {
            return None;
        }
        i = index + c.len_utf8();
    }
    let colon = value.find(':')?;
    let scheme = &value[..colon];
    if scheme.is_empty()
        || !scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return None;
    }
    let rest = value[colon + 1..].strip_prefix("//")?;
    if rest.contains('#') {
        return None;
    }
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let after = &rest[end..];
    if after.contains(['[', ']']) || authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = if authority.starts_with('[') {
        let close = authority.find(']')?;
        let inner = &authority[1..close];
        inner.parse::<std::net::Ipv6Addr>().ok()?;
        (&authority[..=close], &authority[close + 1..])
    } else {
        let split = authority.find(':').unwrap_or(authority.len());
        let host = &authority[..split];
        if !(ipv4(host) || hostname(host)) {
            return None;
        }
        (host, &authority[split..])
    };
    let port = match port.strip_prefix(':') {
        Some(digits)
            if !digits.bytes().all(|b| b.is_ascii_digit())
                || (!digits.is_empty() && digits.parse::<i32>().is_err()) =>
        {
            return None;
        }
        Some(digits) => Some(digits),
        None if !port.is_empty() => return None,
        None => None,
    };
    Some(ServerUri {
        scheme,
        host,
        port,
        rest: after,
    })
}

fn ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

/// Java's `parseHostname`: labels of letters, digits and inner hyphens, an optional final dot, and a rightmost label
/// that starts with a letter when there is more than one.
fn hostname(host: &str) -> bool {
    let trimmed = host.strip_suffix('.').unwrap_or(host);
    if trimmed.is_empty() {
        return false;
    }
    let labels: Vec<&str> = trimmed.split('.').collect();
    let label_ok = |l: &str| {
        !l.is_empty()
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    labels.iter().all(|l| label_ok(l))
        && (labels.len() == 1
            || labels
                .last()
                .is_some_and(|l| l.starts_with(|c: char| c.is_ascii_alphabetic())))
}

/// What the server's environment says about sign-in, read once at start as Kotlin's `Main.kt` reads it.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// The provider `WORDPERCH_OIDC_*` sets, which wins over the owner's.
    pub provider: Option<OidcSettings>,
    /// The origin and base path an owner-set provider sends browsers back to: the first trusted HTTPS origin, else
    /// the first trusted origin (`http://127.0.0.1:{local port}`).
    pub callback_base: String,
    /// `WORDPERCH_ALLOW_PRIVATE_HTTP=true`.
    pub allow_http: bool,
    /// `WORDPERCH_PASSWORD_SIGN_IN=on`: password sign-in stays on whatever the owner chose.
    pub password_forced: bool,
}

impl Environment {
    /// Reads the environment through `var`, which returns set values unchanged (empty ones included), as Kotlin's
    /// `env[name]` does. `origins` are the trusted origins in Kotlin's order, `public` the trimmed
    /// `WORDPERCH_PUBLIC_ORIGIN` without a trailing `/`, `base` the base path and `local_port` Kotlin's
    /// `WORDPERCH_LOCAL_PORT`.
    pub fn read(
        var: &dyn Fn(&str) -> Option<String>,
        origins: &[String],
        public: &str,
        base: &str,
        local_port: u16,
    ) -> std::result::Result<Self, String> {
        let allow_http = var("WORDPERCH_ALLOW_PRIVATE_HTTP").as_deref() == Some("true");
        let callback_origin = origins
            .iter()
            .find(|o| o.starts_with("https://"))
            .or_else(|| origins.first())
            .cloned()
            .unwrap_or_default();
        let public = if public.is_empty() {
            format!("http://localhost:{local_port}")
        } else {
            public.to_owned()
        };
        Ok(Self {
            provider: environment_provider(var, &format!("{public}{base}"), allow_http)?,
            callback_base: format!("{callback_origin}{base}"),
            allow_http,
            password_forced: var("WORDPERCH_PASSWORD_SIGN_IN").as_deref() == Some("on"),
        })
    }
}

/// Kotlin's `OidcSettings.fromEnvironment`.
fn environment_provider(
    var: &dyn Fn(&str) -> Option<String>,
    callback_base: &str,
    allow_http: bool,
) -> std::result::Result<Option<OidcSettings>, String> {
    let set = |name: &str| var(name).map(|v| kotlin::trim(&v).to_owned()).filter(|v| !v.is_empty());
    let Some(issuer) = set("WORDPERCH_OIDC_ISSUER") else {
        return Ok(None);
    };
    let list = |name: &str| -> Vec<String> {
        var(name)
            .unwrap_or_default()
            .split(',')
            .map(|s| kotlin::trim(s).to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let number = |name: &str| -> std::result::Result<Option<i64>, String> {
        set(name)
            .map(|v| {
                v.parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or(format!("Set {name} to a whole number."))
            })
            .transpose()
    };
    let secret = match var("WORDPERCH_OIDC_CLIENT_SECRET_FILE").filter(|f| !blank(f)) {
        Some(file) => {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("The OIDC client secret file: {e}"))?;
            let text = kotlin::trim(&text).to_owned();
            if text.is_empty() {
                return Err("The OIDC client secret file is empty.".into());
            }
            Some(text)
        }
        None => None,
    };
    let mut scopes = vec!["openid".to_owned()];
    let named = list("WORDPERCH_OIDC_SCOPES");
    scopes.extend(if named.is_empty() {
        vec!["profile".to_owned()]
    } else {
        named
    });
    let settings = OidcSettings::new(
        issuer,
        kotlin::trim(&var("WORDPERCH_OIDC_CLIENT_ID").unwrap_or_default()).to_owned(),
        secret,
        set("WORDPERCH_OIDC_NAME").unwrap_or_else(|| "single sign-on".into()),
        format!("{callback_base}/api/v2/auth/oidc/callback"),
        distinct(scopes),
        set("WORDPERCH_OIDC_ROLE_CLAIM").unwrap_or_else(|| "groups".into()),
        list("WORDPERCH_OIDC_READER_ROLES"),
        list("WORDPERCH_OIDC_ADMIN_ROLES"),
        allow_http,
        number("WORDPERCH_OIDC_CHECK_MINUTES")?.map_or(CHECK_SECONDS, |m| m.saturating_mul(60)),
        number("WORDPERCH_OIDC_SESSION_HOURS")?.map_or(CONFIRMED_SECONDS, |h| h.saturating_mul(3600)),
    );
    settings.map(Some).map_err(|message| {
        if message == "oidc_misconfigured" {
            "WORDPERCH_OIDC_ISSUER or the public origin is not an address WordPerch accepts.".to_owned()
        } else {
            message.to_owned()
        }
    })
}

/// A `server_setting` value.
pub fn text(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM server_setting WHERE name=?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

/// A setting holding a JSON list of strings; anything else reads as empty.
fn list(db: &Connection, name: &str) -> Result<Vec<String>> {
    Ok(text(db, name)?
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default())
}

fn secret(db: &Connection, name: &str) -> Result<Option<Vec<u8>>> {
    Ok(db
        .query_row("SELECT ciphertext FROM server_secret WHERE name=?", [name], |row| {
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

/// Kotlin's `IdentityProvider.settingsOf` for an owner-set provider.
#[expect(clippy::too_many_arguments, reason = "the stored settings, one by one")]
fn settings_of(
    env: &Environment,
    issuer: &str,
    client_id: &str,
    secret: Option<String>,
    name: &str,
    role_claim: &str,
    admins: Vec<String>,
    readers: Vec<String>,
) -> std::result::Result<OidcSettings, &'static str> {
    OidcSettings::new(
        kotlin::trim(issuer).to_owned(),
        kotlin::trim(client_id).to_owned(),
        secret,
        kotlin::trim(name).to_owned(),
        format!("{}/api/v2/auth/oidc/callback", env.callback_base),
        vec!["openid".into(), "profile".into(), "email".into()],
        kotlin::trim(role_claim).to_owned(),
        readers,
        admins,
        env.allow_http,
        CHECK_SECONDS,
        CONFIRMED_SECONDS,
    )
}

/// Opens the kept client secret. `Ok(None)` when none is kept; `Err(())` when it can't be opened now.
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

/// The provider readers sign in with now: the environment's, else the owner's when its settings are whole and its
/// kept secret opens, else `None` (Kotlin's `IdentityProvider.oidc`).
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
    Ok(settings_of(
        env,
        &issuer,
        &text(db, CLIENT_ID)?.unwrap_or_default(),
        secret,
        &text(db, NAME)?.unwrap_or_else(|| "single sign-on".into()),
        &text(db, ROLE_CLAIM)?.unwrap_or_else(|| "groups".into()),
        list(db, ADMIN_GROUPS)?,
        list(db, READER_GROUPS)?,
    )
    .ok())
}

/// Whether readers may sign in with their Kavita password or key (Kotlin's `IdentityProvider.passwordSignIn()`):
/// always while the environment forces it or no provider is in use, otherwise unless the owner turned it off.
///
/// `key` is the installation key when Kotlin serves a library, else `None` (see the module notes): an owner-set
/// provider with a kept secret is only in use while that secret opens.
pub fn password_sign_in(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<bool> {
    Ok(env.password_forced || provider(db, env, key)?.is_none() || text(db, PASSWORD)?.as_deref() != Some("false"))
}

/// What a provider group lets its members do. Libraries are kept as Kotlin's `ProviderId` strings.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct GroupPermission {
    pub group: String,
    pub libraries: Option<Vec<String>>,
    pub download: bool,
    pub upload: bool,
    pub metadata: bool,
    pub intelligence: bool,
}

/// `GroupPermission` as the owner sends it: Kotlin's default `Json`, so unknown keys and wrong types are refused.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct GroupPermissionInput {
    group: String,
    #[serde(default)]
    libraries: Option<Vec<ProviderIdInput>>,
    #[serde(default = "yes")]
    download: bool,
    #[serde(default = "yes")]
    upload: bool,
    #[serde(default = "yes")]
    metadata: bool,
    #[serde(default = "yes")]
    intelligence: bool,
}

const fn yes() -> bool {
    true
}

/// Kotlin's `ProviderIdSerializer` reading JSON: any primitive's content (a number's text, `true`, even `null`).
#[derive(Debug)]
pub struct ProviderIdInput(String);

impl<'de> Deserialize<'de> for ProviderIdInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::Array(_) | Value::Object(_) => Err(serde::de::Error::custom("ID expected")),
            other => Ok(Self(primitive_content(&other).unwrap_or_else(|| "null".into()))),
        }
    }
}

/// A JSON primitive's content as kotlinx's `JsonPrimitive.contentOrNull` gives it: a string's text, a number's or a
/// boolean's literal; `None` for null and for arrays and objects.
pub fn primitive_content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

impl From<GroupPermissionInput> for GroupPermission {
    fn from(input: GroupPermissionInput) -> Self {
        Self {
            group: input.group,
            libraries: input.libraries.map(|l| l.into_iter().map(|id| id.0).collect()),
            download: input.download,
            upload: input.upload,
            metadata: input.metadata,
            intelligence: input.intelligence,
        }
    }
}

impl Serialize for GroupPermission {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct as _;
        let mut out = serializer.serialize_struct("GroupPermission", 6)?;
        out.serialize_field("group", &self.group)?;
        out.serialize_field(
            "libraries",
            &self
                .libraries
                .as_ref()
                .map(|l| l.iter().map(|id| permissions::provider_id(id)).collect::<Vec<_>>()),
        )?;
        out.serialize_field("download", &self.download)?;
        out.serialize_field("upload", &self.upload)?;
        out.serialize_field("metadata", &self.metadata)?;
        out.serialize_field("intelligence", &self.intelligence)?;
        out.end()
    }
}

/// Kotlin's `IdentityProvider.groupName`.
pub fn group_name(name: &str) -> bool {
    let name = kotlin::trim(name);
    !name.is_empty() && kotlin::utf16_len(name) <= 128 && !name.chars().any(kotlin::is_iso_control)
}

/// Every group mapping, by group name.
pub fn groups(db: &Connection) -> Result<Vec<GroupPermission>> {
    let mut statement = db.prepare(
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

/// Kotlin's `GroupPermissions.valid`.
pub fn groups_valid(groups: &[GroupPermission]) -> bool {
    let names = distinct(groups.iter().map(|g| kotlin::trim(&g.group).to_owned()));
    groups.len() <= MAX_GROUPS
        && names.len() == groups.len()
        && groups.iter().all(|g| {
            group_name(&g.group)
                && g.libraries.as_ref().is_none_or(|l| {
                    l.len() <= 1000
                        && l.iter().all(|id| {
                            !id.is_empty()
                                && kotlin::utf16_len(id) <= MAX_LIBRARY_ID
                                && !id.chars().any(kotlin::is_iso_control)
                        })
                })
        })
}

/// Replaces every group mapping (Kotlin's `GroupPermissions.replace`).
pub fn replace_groups(db: &Transaction<'_>, groups: &[GroupPermission], now: i64) -> Result<()> {
    db.execute("DELETE FROM oidc_group_permission", [])?;
    for g in groups {
        let libraries = g
            .libraries
            .as_ref()
            .map(|l| permissions::library_json(&kotlin_sorted(distinct(l.iter().cloned()))));
        db.execute(
            "INSERT INTO oidc_group_permission VALUES(?,?,?,?,?,?,?)",
            params![
                kotlin::trim(&g.group),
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

/// What `groups` allow together, or `None` when no mapping names any of them (Kotlin's `GroupPermissions.merged`).
fn merged(mappings: &[GroupPermission], groups: &[String]) -> Option<Stored> {
    let matched: Vec<&GroupPermission> = mappings.iter().filter(|m| groups.contains(&m.group)).collect();
    if matched.is_empty() {
        return None;
    }
    let libraries = if matched.iter().any(|m| m.libraries.is_none()) {
        None
    } else {
        Some(kotlin_sorted(distinct(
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

/// Sets `principal`'s permissions from their provider `groups`, keeping the owner's request limits; leaves a reader
/// the owner set by hand alone, and does nothing while no group is mapped (Kotlin's `GroupPermissions.apply`).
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

/// The owner's view of sign-in (Kotlin's `IdentitySetup`), in its field order with nulls written out.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub source: Option<&'static str>,
    pub issuer: Option<String>,
    pub client_id: Option<String>,
    pub name: Option<String>,
    pub has_secret: bool,
    pub role_claim: String,
    pub admin_groups: Vec<String>,
    pub reader_groups: Vec<String>,
    pub redirect_uri: String,
    pub logout_uri: String,
    pub password_sign_in: bool,
    pub password_sign_in_forced: bool,
    pub groups: Vec<GroupPermission>,
}

/// Kotlin's `IdentityProvider.body()`.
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
            Some(s) => kotlin_sorted(s.admin_roles.clone()),
            None => list(db, ADMIN_GROUPS)?,
        },
        reader_groups: match &settings {
            Some(s) => kotlin_sorted(s.reader_roles.clone()),
            None => list(db, READER_GROUPS)?,
        },
        redirect_uri: settings.as_ref().map_or(redirect, |s| s.redirect_uri.clone()),
        logout_uri: settings.as_ref().map_or(logout, OidcSettings::logout_uri),
        password_sign_in: password_sign_in(db, env, key)?,
        password_sign_in_forced: env.password_forced,
        groups: groups(db)?,
    })
}

/// The owner's provider as they send it (Kotlin's `IdentitySetupChange`). A missing `clientSecret` keeps the one
/// kept; an empty one removes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Change {
    issuer: String,
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
    name: String,
    #[serde(default = "groups_claim")]
    role_claim: String,
    #[serde(default)]
    admin_groups: Vec<String>,
    #[serde(default)]
    reader_groups: Vec<String>,
}

fn groups_claim() -> String {
    "groups".into()
}

/// What to do with the kept client secret when saving.
#[derive(Debug, PartialEq, Eq)]
pub enum SecretChange {
    Keep,
    Remove,
    /// Seal and keep this one.
    Set,
}

/// A change checked up to the provider's answer: the settings to ask the provider about, then to keep.
#[derive(Debug)]
pub struct Checked {
    pub settings: OidcSettings,
    pub secret: SecretChange,
    admin_groups: Vec<String>,
    reader_groups: Vec<String>,
}

/// The first half of Kotlin's `IdentityProvider.save`, before it asks the provider for its discovery document.
/// `Ok(Err(reason))` is a refusal: `oidc_managed_by_environment`, `oidc_misconfigured` or `oidc_secret_unavailable`.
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
        Some(s) if kotlin::utf16_len(&s) > 512 || s.chars().any(kotlin::is_iso_control) => {
            return Ok(Err("oidc_misconfigured"));
        }
        Some(s) => (Some(kotlin::trim(&s).to_owned()), SecretChange::Set),
    };
    let Ok(settings) = settings_of(
        env,
        &change.issuer,
        &change.client_id,
        secret,
        &change.name,
        &change.role_claim,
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

/// Keeps a change the provider answered for (the end of Kotlin's `save`). `sealed` is the new secret, sealed with
/// [`aad::OIDC_CLIENT_SECRET`], when the change sets one.
pub fn save(db: &Transaction<'_>, checked: &Checked, sealed: Option<&[u8]>, now: i64) -> Result<()> {
    let s = &checked.settings;
    put(db, ISSUER, &s.issuer)?;
    put(db, CLIENT_ID, &s.client_id)?;
    put(db, NAME, &s.name)?;
    put(db, ROLE_CLAIM, &s.role_claim)?;
    let json = |list: &[String]| {
        serde_json::to_string(&list.iter().map(|g| kotlin::trim(g)).collect::<Vec<_>>())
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

/// Removes the owner's provider (Kotlin's `remove`). Refused while password sign-in is off, so nobody is left
/// without a way in: `Ok(Err(reason))`.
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

/// Turns password sign-in on or off (Kotlin's `passwordSignIn(on)`). Off needs a provider in use.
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

/// `PUT /api/v2/admin/sign-in/password`'s body.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordChange {
    pub on: bool,
}

/// An email in the shape `local@domain`, trimmed and in lower case, or `None` (Kotlin's `normalEmail`).
pub fn normal_email(raw: &str) -> Option<String> {
    let email = kotlin::trim(raw).to_lowercase();
    let length = kotlin::utf16_len(&email);
    let (local, domain) = email.split_once('@')?;
    ((3..=254).contains(&length)
        && !email
            .chars()
            .any(|c| kotlin::is_whitespace(c) || kotlin::is_iso_control(c))
        && !domain.contains('@')
        && !local.is_empty()
        && domain.contains('.')
        && !email.ends_with('.'))
    .then_some(email)
}

/// The reader the owner named by `email` (Kotlin's `SignInEmails.reader`).
pub fn reader_for_email(db: &Connection, email: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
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
    fn emails_follow_kotlin() {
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
        let sorted = kotlin_sorted(vec!["\u{FF21}".into(), "😀".into(), "b".into()]);
        assert_eq!(sorted, vec!["b", "😀", "\u{FF21}"]);
    }
}
