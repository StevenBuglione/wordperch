use std::fmt;
use std::sync::Arc;

use oci_client::secrets::RegistryAuth;
use reqwest::Url;

use super::{Problem, Reference, Registry};

#[derive(Clone)]
pub struct PullAccess(Arc<Grant>);

struct Grant {
    origin: Url,
    prefix: String,
    auth: RegistryAuth,
}

impl fmt::Debug for PullAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PullAccess").finish_non_exhaustive()
    }
}

impl PullAccess {
    pub fn new(source: &Reference, path: &str, user: Option<&str>, secret: &str) -> Result<Self, Problem> {
        let valid = |text: &str| !text.is_empty() && text.len() <= 8192 && !text.chars().any(char::is_control);
        if !valid(secret) || user.is_some_and(|user| !valid(user) || user.contains(':')) {
            return Err(Problem::SignIn);
        }
        let host = source.registry();
        let scope = Registry::address(&format!("{host}/{path}")).ok_or(Problem::SignIn)?;
        if host != source.resolve_registry()
            || scope.registry() != host
            || scope.repository() != path
            || !within(source.repository(), path)
        {
            return Err(Problem::SignIn);
        }
        let origin = Url::parse(&format!("https://{host}/")).map_err(|_| Problem::SignIn)?;
        let auth = match user {
            Some(user) => RegistryAuth::Basic(user.to_owned(), secret.to_owned()),
            None => RegistryAuth::Bearer(secret.to_owned()),
        };
        Ok(Self(Arc::new(Grant {
            origin,
            prefix: path.to_owned(),
            auth,
        })))
    }

    pub(super) fn auth(&self) -> &RegistryAuth {
        &self.0.auth
    }

    pub(super) fn permits(&self, at: &Reference) -> bool {
        within(at.repository(), &self.0.prefix)
            && Url::parse(&format!("https://{}/", at.resolve_registry()))
                .is_ok_and(|url| self.0.origin.origin() == url.origin())
    }

    pub(super) fn accepts(&self, url: &Url) -> bool {
        if self.0.origin.origin() != url.origin() || !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        match url.path() {
            "/v2/" | "/v2" | "/token" | "/oauth2/token" => true,
            path => path
                .strip_prefix("/v2/")
                .is_some_and(|target| !target.contains('%') && within(target, &self.0.prefix)),
        }
    }
}

fn within(path: &str, parent: &str) -> bool {
    path == parent || path.strip_prefix(parent).is_some_and(|suffix| suffix.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_only_reaches_its_exact_private_origin_and_paths() {
        let at = Registry::address("books.example:8443/school/index").unwrap();
        for path in ["", "scho", "school/../staff", "other", "school:tag"] {
            assert!(PullAccess::new(&at, path, None, "value").is_err());
        }
        let access = PullAccess::new(&at, "school", Some("owner"), "secret").unwrap();
        assert_eq!(format!("{access:?}"), "PullAccess { .. }");
        assert!(access.permits(&at));
        let allows = |url| access.accepts(&Url::parse(url).unwrap());
        assert!(allows(
            "https://books.example:8443/v2/school/lookup/referrers/sha256:abc"
        ));
        assert!(allows("https://books.example:8443/token"));
        for url in [
            "http://books.example:8443/v2/",
            "https://books.example/v2/",
            "https://bad.example:8443/token",
            "https://books.example:8443/v2/school-private/index",
            "https://books.example:8443/v2/school/%2Fother",
            "https://books.example:8443/v2/school/../other",
            "https://books.example:8443/other/token",
        ] {
            assert!(!allows(url));
        }
    }
}
