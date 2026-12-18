//! Where OpenRouter is reached: its own addresses, or stand-ins for tests (#268).
//!
//! `WORDPERCH_OPENROUTER_BASE` (the API for key checks and receipts) and `WORDPERCH_OPENROUTER_MODELS_URL` (the
//! public model list) are for tests only, so a comparison of two servers never reaches the network. Both are read
//! as Kotlin's `Main.kt` reads them (`openRouterBase`, `OpenRouterModels.address`).

/// OpenRouter's API, as `OpenRouterProvider`'s default `base`.
pub const API: &str = "https://openrouter.ai/api/v1";
/// OpenRouter's public model list (`OpenRouterModels.PUBLIC`).
pub const MODELS: &str = "https://openrouter.ai/api/v1/models";

/// The hosts plain HTTP may reach (`OpenRouterProvider.LOOPBACK`).
const LOOPBACK: [&str; 4] = ["127.0.0.1", "localhost", "[::1]", "::1"];

/// OpenRouter's two addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    /// The API root, without a trailing slash: `{api}/key`, `{api}/generation?id=`.
    pub api: String,
    /// The public model list.
    pub models: String,
}

impl Addresses {
    /// Reads both settings. A set value that isn't https, or plain http on this machine, is refused, as Kotlin
    /// refuses it (`OpenRouterProvider` for the API, `OpenRouterModels.address` for the list).
    pub fn read(var: &impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let set = |name: &str| var(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let api = match set("WORDPERCH_OPENROUTER_BASE") {
            None => API.to_owned(),
            Some(value) => {
                let value = value.strip_suffix('/').unwrap_or(&value).to_owned();
                if !allowed(&value, true) {
                    return Err("OpenRouter needs https".into());
                }
                value
            }
        };
        let models = match set("WORDPERCH_OPENROUTER_MODELS_URL") {
            None => MODELS.to_owned(),
            Some(value) if allowed(&value, false) => value,
            Some(_) => return Err("WORDPERCH_OPENROUTER_MODELS_URL must be https, or http on this machine.".into()),
        };
        Ok(Self { api, models })
    }
}

/// Why Kotlin's `OpenRouterProvider` refuses `WORDPERCH_OPENROUTER_BASE` once a route is built with it, in its two
/// `require`s' words: not https (or plain http on this machine), then a user, query or fragment. `None` when it is
/// unset or allowed.
pub fn api_refusal(var: &impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    let value = var("WORDPERCH_OPENROUTER_BASE")
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())?;
    let value = value.strip_suffix('/').unwrap_or(&value);
    // `java.net.URI` keeps the scheme's case, and an https address needs no host.
    let Some((scheme, rest)) = value.split_once("://") else {
        return Some("OpenRouter needs https");
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map_or(host_port.to_owned(), |(h, _)| format!("{h}]"))
    } else {
        host_port.split(':').next().unwrap_or("").to_owned()
    };
    if !(scheme == "https" || scheme == "http" && LOOPBACK.contains(&host.as_str())) {
        Some("OpenRouter needs https")
    } else if authority.contains('@') || value.contains('?') || value.contains('#') {
        Some("Failed requirement.")
    } else {
        None
    }
}

/// `https://…`, or `http://` to a loopback host; with [`strict`], also no user, query or fragment.
fn allowed(url: &str, strict: bool) -> bool {
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => return false,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if strict && (authority.contains('@') || url.contains('?') || url.contains('#')) {
        return false;
    }
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if host_port.starts_with('[') {
        host_port.split_once(']').map_or(host_port, |(h, _)| h).to_owned() + "]"
    } else {
        host_port.split(':').next().unwrap_or("").to_owned()
    };
    match scheme.as_str() {
        "https" => !host.is_empty(),
        "http" => LOOPBACK.contains(&host.to_ascii_lowercase().as_str()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Addresses, String> {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
        Addresses::read(&|name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
    }

    #[test]
    fn a_refused_api_is_refused_in_kotlins_words() {
        let refusal =
            |base: &str| api_refusal(&|name: &str| (name == "WORDPERCH_OPENROUTER_BASE").then(|| base.to_owned()));
        assert_eq!(refusal(" "), None);
        assert_eq!(refusal("http://127.0.0.1:9/api/v1/"), None);
        assert_eq!(refusal("http://example.com/api"), Some("OpenRouter needs https"));
        assert_eq!(refusal("HTTPS://example.com/api"), Some("OpenRouter needs https"));
        assert_eq!(refusal("https://user@example.com/api"), Some("Failed requirement."));
        assert_eq!(refusal("https://example.com/api?x=1"), Some("Failed requirement."));
    }

    #[test]
    fn unset_or_blank_is_openrouter_itself() {
        let own = Addresses {
            api: API.into(),
            models: MODELS.into(),
        };
        assert_eq!(read(&[]), Ok(own.clone()));
        assert_eq!(
            read(&[
                ("WORDPERCH_OPENROUTER_BASE", "  "),
                ("WORDPERCH_OPENROUTER_MODELS_URL", "")
            ]),
            Ok(own)
        );
    }

    #[test]
    fn a_stand_in_on_this_machine_or_https_is_taken() {
        let local = read(&[
            (
                "WORDPERCH_OPENROUTER_BASE",
                " http://127.0.0.1:4100/openrouter/api/v1/ ",
            ),
            (
                "WORDPERCH_OPENROUTER_MODELS_URL",
                "http://localhost:4100/openrouter/api/v1/models",
            ),
        ]);
        assert_eq!(
            local,
            Ok(Addresses {
                api: "http://127.0.0.1:4100/openrouter/api/v1".into(),
                models: "http://localhost:4100/openrouter/api/v1/models".into(),
            })
        );
        assert!(read(&[("WORDPERCH_OPENROUTER_BASE", "https://router.example.test/api/v1")]).is_ok());
        assert!(read(&[("WORDPERCH_OPENROUTER_BASE", "http://[::1]:9/api")]).is_ok());
    }

    #[test]
    fn plain_http_elsewhere_and_odd_addresses_are_refused() {
        for (name, value) in [
            ("WORDPERCH_OPENROUTER_BASE", "http://192.168.1.4/api/v1"),
            ("WORDPERCH_OPENROUTER_BASE", "https://user@router.test/api"),
            ("WORDPERCH_OPENROUTER_BASE", "https://router.test/api?x=1"),
            ("WORDPERCH_OPENROUTER_BASE", "ftp://127.0.0.1/api"),
            ("WORDPERCH_OPENROUTER_MODELS_URL", "http://router.test/models"),
            ("WORDPERCH_OPENROUTER_MODELS_URL", "openrouter.ai/api/v1/models"),
        ] {
            assert!(read(&[(name, value)]).is_err(), "{name}={value}");
        }
    }
}
