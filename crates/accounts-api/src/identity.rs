use crate::permissions;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::fmt;
use wordperch_core::db::Db;
use wordperch_core::utf16;
use wordperch_crypto::Aead;

pub fn distinct(list: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

pub fn blank(text: &str) -> bool {
    text.chars().all(utf16::is_whitespace)
}

#[derive(Clone, PartialEq, Eq)]
pub struct OidcSettings {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub name: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    pub role_claim: String,
    pub reader_roles: Vec<String>,
    pub admin_roles: Vec<String>,
    pub allow_http: bool,
    pub check_seconds: i64,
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

pub const CONFIRMED_SECONDS: i64 = 12 * 3600;

pub const CHECK_SECONDS: i64 = 15 * 60;

impl OidcSettings {
    pub fn checked(self) -> Result<Self, &'static str> {
        let Self {
            issuer,
            client_id,
            client_secret,
            name,
            redirect_uri,
            scopes,
            role_claim,
            reader_roles,
            admin_roles,
            allow_http,
            check_seconds,
            confirmed_seconds,
        } = self;
        if blank(&client_id) || utf16::utf16_len(&client_id) > 256 {
            return Err("Set WORDPERCH_OIDC_CLIENT_ID.");
        }
        if blank(&name) || utf16::utf16_len(&name) > 40 || name.chars().any(utf16::is_iso_control) {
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

    pub fn logout_uri(&self) -> String {
        self.redirect_uri.replace("/callback", "/backchannel-logout")
    }
}

pub fn endpoint(value: &str, allow_http: bool) -> bool {
    let Some((scheme, host)) = java_uri_host(value) else {
        return false;
    };
    scheme == "https" || (scheme == "http" && (allow_http || matches!(host, "localhost" | "127.0.0.1" | "[::1]")))
}

pub fn java_uri_host(value: &str) -> Option<(&str, &str)> {
    java_server_uri(value).map(|uri| (uri.scheme, uri.host))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerUri<'a> {
    pub scheme: &'a str,
    pub host: &'a str,
    pub port: Option<&'a str>,
    pub rest: &'a str,
}

pub fn java_server_uri(value: &str) -> Option<ServerUri<'_>> {
    let bytes = value.as_bytes();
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
            !utf16::is_iso_control(c) && !c.is_whitespace() && !matches!(c, '\u{A0}' | '\u{2007}' | '\u{202F}')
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

pub fn ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

pub fn hostname(host: &str) -> bool {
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

#[derive(Debug, Clone, Default)]
pub struct Environment {
    pub provider: Option<OidcSettings>,
    pub callback_base: String,
    pub allow_http: bool,
    pub password_forced: bool,
}

impl Environment {
    pub fn read(
        var: &dyn Fn(&str) -> Option<String>,
        origins: &[String],
        public: &str,
        base: &str,
        local_port: u16,
    ) -> Result<Self, String> {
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

pub fn environment_provider(
    var: &dyn Fn(&str) -> Option<String>,
    callback_base: &str,
    allow_http: bool,
) -> Result<Option<OidcSettings>, String> {
    let set = |name: &str| var(name).map(|v| utf16::trim(&v).to_owned()).filter(|v| !v.is_empty());
    let Some(issuer) = set("WORDPERCH_OIDC_ISSUER") else {
        return Ok(None);
    };
    let list = |name: &str| -> Vec<String> {
        var(name)
            .unwrap_or_default()
            .split(',')
            .map(|s| utf16::trim(s).to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let number = |name: &str| -> Result<Option<i64>, String> {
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
            let text = utf16::trim(&text).to_owned();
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
    let settings = OidcSettings {
        issuer,
        client_id: utf16::trim(&var("WORDPERCH_OIDC_CLIENT_ID").unwrap_or_default()).to_owned(),
        client_secret: secret,
        name: set("WORDPERCH_OIDC_NAME").unwrap_or_else(|| "single sign-on".into()),
        redirect_uri: format!("{callback_base}/api/v2/auth/oidc/callback"),
        scopes: distinct(scopes),
        role_claim: set("WORDPERCH_OIDC_ROLE_CLAIM").unwrap_or_else(|| "groups".into()),
        reader_roles: list("WORDPERCH_OIDC_READER_ROLES"),
        admin_roles: list("WORDPERCH_OIDC_ADMIN_ROLES"),
        allow_http,
        check_seconds: number("WORDPERCH_OIDC_CHECK_MINUTES")?.map_or(CHECK_SECONDS, |m| m.saturating_mul(60)),
        confirmed_seconds: number("WORDPERCH_OIDC_SESSION_HOURS")?
            .map_or(CONFIRMED_SECONDS, |h| h.saturating_mul(3600)),
    }
    .checked();
    settings.map(Some).map_err(|message| {
        if message == "oidc_misconfigured" {
            "WORDPERCH_OIDC_ISSUER or the public origin is not an address WordPerch accepts.".to_owned()
        } else {
            message.to_owned()
        }
    })
}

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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct GroupPermissionInput {
    pub group: String,
    #[serde(default)]
    pub libraries: Option<Vec<ProviderIdInput>>,
    #[serde(default = "yes")]
    pub download: bool,
    #[serde(default = "yes")]
    pub upload: bool,
    #[serde(default = "yes")]
    pub metadata: bool,
    #[serde(default = "yes")]
    pub intelligence: bool,
}

pub const fn yes() -> bool {
    true
}

#[derive(Debug)]
pub struct ProviderIdInput(pub String);

impl<'de> Deserialize<'de> for ProviderIdInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::Array(_) | Value::Object(_) => Err(serde::de::Error::custom("ID expected")),
            other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => {
                Ok(Self(primitive_content(&other).unwrap_or_else(|| "null".into())))
            }
        }
    }
}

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
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Change {
    pub issuer: String,
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    pub name: String,
    #[serde(default = "groups_claim")]
    pub role_claim: String,
    #[serde(default)]
    pub admin_groups: Vec<String>,
    #[serde(default)]
    pub reader_groups: Vec<String>,
}

pub fn groups_claim() -> String {
    "groups".into()
}

#[derive(Debug, PartialEq, Eq)]
pub enum SecretChange {
    Keep,
    Remove,
    Set,
}

#[derive(Debug)]
pub struct Checked {
    pub settings: OidcSettings,
    pub secret: SecretChange,
    pub admin_groups: Vec<String>,
    pub reader_groups: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordChange {
    pub on: bool,
}

pub trait Identity<D: Db> {
    fn provider(db: &D::Conn, env: &Environment, key: Option<&Aead>) -> Result<Option<OidcSettings>, D::Failure>;
    fn password_sign_in(db: &D::Conn, env: &Environment, key: Option<&Aead>) -> Result<bool, D::Failure>;
    fn groups_valid(groups: &[GroupPermission]) -> bool;
    fn replace_groups(db: &D::Tx<'_>, groups: &[GroupPermission], now: i64) -> Result<(), D::Failure>;
    fn apply_groups(db: &D::Tx<'_>, principal: &str, groups: &[String], now: i64) -> Result<(), D::Failure>;
    fn setup(db: &D::Conn, env: &Environment, key: Option<&Aead>) -> Result<Setup, D::Failure>;
    fn check(
        db: &D::Conn,
        env: &Environment,
        key: Option<&Aead>,
        change: Change,
    ) -> Result<Result<Checked, &'static str>, D::Failure>;
    fn save(db: &D::Tx<'_>, checked: &Checked, sealed: Option<&[u8]>, now: i64) -> Result<(), D::Failure>;
    fn remove(db: &D::Tx<'_>, env: &Environment) -> Result<Result<(), &'static str>, D::Failure>;
    fn set_password_sign_in(
        db: &D::Tx<'_>,
        env: &Environment,
        key: Option<&Aead>,
        on: bool,
    ) -> Result<Result<(), &'static str>, D::Failure>;
    fn normal_email(raw: &str) -> Option<String>;
}
