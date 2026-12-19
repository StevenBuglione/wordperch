use wordperch_core::utf16;

use super::{
    AccountModel, BASE_IMAGE, CLIENT, Declaration, Destination, Execution, HOST, MONOGRAM, PROGRAM, SCOPE, SHA256,
    SITE, TOOL, VERSION, matches,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Acp,
    StreamJson,
    AppServer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    None,
    PasteCode,
    DeviceCode,
    OauthRelay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessRecipe {
    pub program: String,
    pub version: String,
    pub source: String,
    pub sha256: Option<String>,
    pub signature: Option<String>,
    pub base_image: Option<String>,
    pub launch: LaunchMode,
    pub egress: Vec<String>,
    pub tools: Vec<String>,
    pub sign_in: SignInMethod,
    pub unmodified: bool,
    pub memory_mib: i32,
    pub processes: i32,
}

impl HarnessRecipe {
    pub fn problems(&self, destination: Destination, account: AccountModel) -> Vec<String> {
        let mut out = Vec::new();
        let mut add = |ok: bool, text: &str| {
            if !ok {
                out.push(text.to_owned());
            }
        };
        add(matches(&PROGRAM, &self.program), "program must be a lowercase word");
        add(matches(&VERSION, &self.version), "version is invalid");
        add(self.source.starts_with("https://"), "source must be an https address");
        add(
            self.sha256.is_some() != self.signature.is_some(),
            "give exactly one of sha256 and signature",
        );
        add(
            self.sha256.as_deref().is_none_or(|s| matches(&SHA256, s)),
            "sha256 must be 64 lowercase hex digits",
        );
        add(
            self.signature.as_deref().is_none_or(|s| s.starts_with("https://")),
            "signature must be an https address",
        );
        add(
            self.base_image.as_deref().is_none_or(|s| matches(&BASE_IMAGE, s)),
            "baseImage must be pinned by digest",
        );
        add(
            !(self.egress.is_empty() && destination == Destination::Remote),
            "a remote harness needs egress hosts",
        );
        for host in &self.egress {
            if !matches(&HOST, host) {
                out.push(format!("egress host '{host}' is invalid"));
            }
        }
        for tool in &self.tools {
            if !matches(&TOOL, tool) {
                out.push(format!("tool '{tool}' is not allowed"));
            }
        }
        if account == AccountModel::ReaderSignIn && self.sign_in == SignInMethod::None {
            out.push("a reader sign-in needs a method".to_owned());
        }
        if !(128..=8192).contains(&self.memory_mib) || !(16..=4096).contains(&self.processes) {
            out.push("limits are out of range".to_owned());
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSignIn {
    pub host: String,
    pub device_endpoint: String,
    pub token_endpoint: String,
    pub verification_host: String,
    pub scope: Option<String>,
    pub client_id: Option<String>,
    pub registration_endpoint: Option<String>,
}

impl DeviceSignIn {
    pub fn within(&self, name: &str) -> bool {
        let (name, host) = (name.to_lowercase(), self.host.to_lowercase());
        name == host || name.ends_with(&format!(".{host}"))
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !matches(&SITE, &self.host) {
            out.push(format!("device sign-in host '{}' is invalid", self.host));
        }
        let mut addresses = vec![
            ("deviceEndpoint", &self.device_endpoint),
            ("tokenEndpoint", &self.token_endpoint),
        ];
        if let Some(registration) = &self.registration_endpoint {
            addresses.push(("registrationEndpoint", registration));
        }
        for (name, address) in addresses {
            if !self.https_here(address) {
                out.push(format!("{name} must be an https address on {}", self.host));
            }
        }
        if !self.within(&self.verification_host) {
            out.push(format!("verificationHost must be {} or under it", self.host));
        }
        if self.scope.as_deref().is_some_and(|s| !matches(&SCOPE, s)) {
            out.push("scope is invalid".to_owned());
        }
        if self.client_id.is_none() == self.registration_endpoint.is_none() {
            out.push("give exactly one of clientId and registrationEndpoint".to_owned());
        }
        if self.client_id.as_deref().is_some_and(|c| !matches(&CLIENT, c)) {
            out.push("clientId is invalid".to_owned());
        }
        out
    }

    fn https_here(&self, address: &str) -> bool {
        let Some(rest) = address.strip_prefix("https://") else {
            return false;
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return false;
        }
        let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
        (port.is_empty() || port == "443") && self.within(host)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branding {
    pub monogram: String,
    pub site: Option<String>,
    pub via: Option<String>,
}

impl Branding {
    pub fn problems(&self, declaration: &Declaration) -> Vec<String> {
        let mut out = Vec::new();
        if !matches(&MONOGRAM, &self.monogram) {
            out.push("monogram must be one or two letters or digits".to_owned());
        }
        if let Some(site) = &self.site {
            if declaration.destination == Destination::Local {
                out.push("a local provider has no site of its own".to_owned());
            } else if !matches(&SITE, site) || !declaration.reaches(site) {
                out.push(format!("site '{site}' is not a host the provider declares"));
            }
        }
        if let Some(via) = &self.via {
            if declaration.execution != Execution::Harness {
                out.push("only a harness carries requests through another program".to_owned());
            }
            if utf16::is_blank(via)
                || utf16::utf16_len(via) > 40
                || via.to_lowercase() == declaration.label.to_lowercase()
            {
                out.push("via must name another program".to_owned());
            }
        }
        out
    }

    pub fn name(&self, label: &str) -> String {
        match &self.via {
            None => label.to_owned(),
            Some(via) => format!("{label} through {via}"),
        }
    }
}
