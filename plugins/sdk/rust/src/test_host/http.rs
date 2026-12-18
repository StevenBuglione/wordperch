//! HTTP in the test host: the server's rules for a plugin's requests, answered only from recorded answers.

use super::State;
use crate::manifest::NETWORK_PREFIX;
use crate::text::length;
use crate::{HttpError, HttpResult};

/// A recorded answer to the plugin's request for one exact URL.
#[derive(Clone, Debug)]
pub struct Recorded {
    method: &'static str,
    url: String,
    answer: Result<HttpResult, HttpError>,
}

impl Recorded {
    /// Answers `GET url` with `status` and `body`.
    pub fn get(url: &str, status: u16, body: &str) -> Self {
        Self::answer("GET", url, status, body)
    }

    /// Answers `POST url` with `status` and `body`.
    pub fn post(url: &str, status: u16, body: &str) -> Self {
        Self::answer("POST", url, status, body)
    }

    fn answer(method: &'static str, url: &str, status: u16, body: &str) -> Self {
        let answer = Ok(HttpResult {
            status,
            body: body.into(),
            headers: Vec::new(),
        });
        Self {
            method,
            url: url.into(),
            answer,
        }
    }

    /// `GET url` fails as the server reports it: `HttpError::Failed` (unreachable, too large) or `Timeout`.
    pub fn get_fails(url: &str, error: HttpError) -> Self {
        Self {
            method: "GET",
            url: url.into(),
            answer: Err(error),
        }
    }

    /// A response header.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        if let Ok(result) = &mut self.answer {
            match result.headers.iter_mut().find(|(key, _)| key == name) {
                Some((_, values)) => values.push(value.into()),
                None => result.headers.push((name.into(), vec![value.into()])),
            }
        }
        self
    }
}

/// A request the plugin sent, with the headers the server adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

const MAX_SENT: usize = 1024 * 1024;
const MAX_BODY: usize = 4 * 1024 * 1024;

/// Headers the server sets itself, which a plugin may not send (`wordperch_plugins::http`).
const RESERVED: &[&str] = &[
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "expect",
    "upgrade",
    "user-agent",
];

/// The server's checks in its order and with its texts (`wordperch_plugins::http::allow` and the `http` import),
/// then the recorded answer.
pub(super) fn send(
    state: &mut State,
    method: &'static str,
    url: &str,
    body: Option<(&str, &str)>,
    headers: &[(String, String)],
) -> Result<HttpResult, HttpError> {
    let grants: Vec<String> = state
        .manifest()
        .permissions
        .iter()
        .filter_map(|p| p.strip_prefix(NETWORK_PREFIX))
        .map(str::to_owned)
        .collect();
    if grants.is_empty() {
        panic!("http: The owner has not granted '{NETWORK_PREFIX}*'. The server traps here, which stops the call.");
    }
    let host = allowed(url, &grants).map_err(HttpError::Refused)?;
    if let Some((name, _)) = headers
        .iter()
        .find(|(name, _)| RESERVED.contains(&name.to_ascii_lowercase().as_str()))
    {
        return Err(HttpError::Refused(format!("The server sets {name} itself.")));
    }
    let mut sent = headers.to_vec();
    if let Some((body, content_type)) = body {
        if length(body) > MAX_SENT {
            return Err(HttpError::Refused("Requests are limited to 1 MiB.".into()));
        }
        sent.push(("Content-Type".into(), content_type.into()));
    }
    sent.push((
        "User-Agent".to_owned(),
        format!("WordPerch-plugin/{}", state.manifest().id),
    ));
    state.sent.push(Sent {
        method,
        url: url.into(),
        headers: sent,
        body: body.map(|(b, _)| b.to_owned()),
    });
    let recorded = state.recorded.iter().find(|r| r.method == method && r.url == url);
    let answer = recorded.unwrap_or_else(|| panic!("no recorded answer for {method} {url} (host {host})"));
    match &answer.answer {
        Ok(result) if result.body.len() > MAX_BODY => {
            Err(HttpError::Failed("The response is larger than 4 MiB.".into()))
        }
        other => other.clone(),
    }
}

/// The URL's host if the server would send to it: a URL with a host, https, no credentials, a host a `network:` grant
/// names. The SDK has no URL parser, so this reads the authority by hand; the server parses with WHATWG's rules.
fn allowed(url: &str, grants: &[String]) -> Result<String, String> {
    let (scheme, rest) = url
        .split_once("://")
        .filter(|(scheme, _)| !scheme.is_empty())
        .ok_or("The address is not a valid URL.")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hostport)) => (Some(userinfo), hostport),
        None => (None, authority),
    };
    let host = match hostport.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => hostport.split(':').next().unwrap_or_default(),
    }
    .to_ascii_lowercase();
    if host.is_empty() {
        return Err("The address has no host.".into());
    }
    if !scheme.eq_ignore_ascii_case("https") {
        return Err("Plugins may only use https.".into());
    }
    if userinfo.is_some() {
        return Err("Addresses may not carry credentials.".into());
    }
    let granted = grants.iter().any(|grant| match grant.strip_prefix('*') {
        Some(suffix) => host.ends_with(suffix),
        None => host == *grant,
    });
    if !granted {
        return Err(format!("The owner has not granted '{NETWORK_PREFIX}{host}'."));
    }
    Ok(host)
}
