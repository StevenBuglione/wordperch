use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use tokio::io::DuplexStream;
use tokio::sync::mpsc;
use wordperch_harness_api::{AccountState, ProgramSignIn};

use super::sandbox::{Sandbox, Started};
use super::{PluggedProvider, status_of};
use crate::providers::lines::Lines;
use crate::providers::pattern::Pattern;
use crate::providers::{AccountStatus, BoxFuture, Failure, Problem, SignIn};

const LONGEST_LINE: usize = 1 << 16;
const LONGEST_ADDRESS: usize = 4096;

static ESCAPES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new("\u{1b}(\\[[0-9;?]*[A-Za-z]|\\][^\u{7}]*\u{7})"));
static ADDRESS: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r#"https://[^\s"'<>\x00-\x1f\x7f]+"#));
static DEVICE_CODE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\b[A-Z0-9]{3,8}-[A-Z0-9]{3,8}\b"));

fn on_host(address: &str, host: &str) -> bool {
    let rest = address.strip_prefix("https://").unwrap_or_default();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    address.len() <= LONGEST_ADDRESS && authority == host
}

fn address(line: &str, host: &str) -> Option<String> {
    let found = ADDRESS.find_iter(line).map(|found| found.as_str());
    let mut trimmed = found.map(|text| text.trim_end_matches(['.', ',', ')', ']']));
    trimmed.find(|text| on_host(text, host)).map(str::to_owned)
}

fn device_code(line: &str) -> Option<String> {
    let rest = ADDRESS.replace_all(line, " ");
    DEVICE_CODE
        .find_iter(&rest)
        .next()
        .map(|found| found.as_str().to_owned())
}

async fn printed(stream: DuplexStream, heard: mpsc::Sender<String>) {
    let mut lines = Lines::bounded(stream, LONGEST_LINE);
    while let Ok(Some(line)) = lines.next().await {
        drop(heard.try_send(ESCAPES.replace_all(&line, "").into_owned()));
    }
}

struct Shown {
    address: String,
    code: Option<String>,
}

async fn shown(run: &Started, host: &str, device: bool) -> Option<Shown> {
    let (send, mut heard) = mpsc::channel(256);
    for stream in [run.0.stdout(), run.0.stderr()].into_iter().flatten() {
        tokio::spawn(printed(stream, send.clone()));
    }
    drop(send);
    let (mut found, mut code) = (None, None);
    while let Some(line) = heard.recv().await {
        found = found.or_else(|| address(&line, host));
        if device {
            code = code.or_else(|| device_code(&line));
        }
        if found.is_some() && (code.is_some() || !device) {
            break;
        }
    }
    found.map(|address| Shown { address, code })
}

fn refused(why: String) -> Failure {
    Failure::with(Problem::SignInFailed, why)
}

pub(super) async fn begin(provider: PluggedProvider, sandbox: Sandbox) -> Result<Box<dyn SignIn>, Failure> {
    let supplied = Arc::clone(&provider.0.supplied);
    let (host, device) = match &supplied.supply.sign_in {
        ProgramSignIn::None => return Ok(Box::new(Ready::of(&supplied.supply.terms))),
        ProgramSignIn::PasteCode { host, .. } => (host.clone(), false),
        ProgramSignIn::DeviceCode { host, .. } => (host.clone(), true),
    };
    let name = &supplied.supply.name;
    let quiet = provider.0.rooms.shared(sandbox.reader());
    let _quiet = quiet.ok_or_else(|| Failure::with(Problem::Unavailable, "is in a live conversation"))?;
    sandbox.configure().await?;
    let run = sandbox.start("sign_in", supplied.supply.sign_in.arguments()).await?;
    let limit = provider.0.times.address;
    let found = tokio::time::timeout(limit, shown(&run, &host, device)).await;
    let Some(shown) = found.ok().flatten() else {
        run.close().await;
        return Err(refused(format!("{name} printed no sign-in address at {host}")));
    };
    if device && shown.code.is_none() {
        run.close().await;
        return Err(refused(format!("{name} printed no code to enter at {host}")));
    }
    let flow = Arc::new(Flow {
        provider,
        sandbox,
        run,
        host,
        shown,
        outcome: Mutex::new(None),
    });
    if device {
        let waiting = Arc::downgrade(&flow);
        let (process, limit) = (Arc::clone(&flow.run.0), flow.provider.0.times.device);
        tokio::spawn(async move {
            let left = process.wait_for(limit).await;
            if let Some(flow) = waiting.upgrade() {
                let connected = left == Some(0) && flow.connected().await.is_ok();
                *flow.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(connected);
            }
        });
    }
    Ok(Box::new(Held(flow)))
}

struct Ready {
    address: String,
    host: String,
}

impl Ready {
    fn of(terms: &str) -> Self {
        let rest = terms.strip_prefix("https://").unwrap_or(terms);
        Self {
            address: terms.to_owned(),
            host: rest.split('/').next().unwrap_or(rest).to_owned(),
        }
    }
}

impl SignIn for Ready {
    fn authorize_url(&self) -> &str {
        &self.address
    }

    fn domain(&self) -> &str {
        &self.host
    }

    fn prepare(&self, _pasted: &str) -> Result<String, Failure> {
        Ok(String::new())
    }

    fn submit(&self, _code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }

    fn finished(&self) -> Option<bool> {
        Some(true)
    }

    fn cancel(&self) {}
}

struct Flow {
    provider: PluggedProvider,
    sandbox: Sandbox,
    run: Started,
    host: String,
    shown: Shown,
    outcome: Mutex<Option<bool>>,
}

impl Flow {
    async fn connected(&self) -> Result<AccountStatus, Failure> {
        match self.provider.0.account(&self.sandbox).await? {
            state @ AccountState::Connected => Ok(status_of(state)),
            AccountState::SignedOut | AccountState::OtherAccount => {
                Err(Failure::with(Problem::SignInFailed, "no account is signed in"))
            }
        }
    }

    async fn submit(&self, code: &str) -> Result<AccountStatus, Failure> {
        let name = &self.provider.0.supplied.supply.name;
        let line = zeroize::Zeroizing::new(format!("{code}\n"));
        let written = self.run.0.write(line.as_bytes()).await;
        self.run.0.close_input().await;
        let left = self.run.0.wait_for(self.provider.0.times.submit).await;
        self.run.close().await;
        if written.is_err() || left != Some(0) {
            return Err(refused(format!("{name} didn't accept the code")));
        }
        self.connected().await
    }
}

struct Held(Arc<Flow>);

impl SignIn for Held {
    fn authorize_url(&self) -> &str {
        &self.0.shown.address
    }

    fn domain(&self) -> &str {
        &self.0.host
    }

    fn user_code(&self) -> Option<&str> {
        self.0.shown.code.as_deref()
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        let code = pasted.trim();
        let shaped = (4..=2048).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_graphic());
        if !shaped || self.0.shown.code.is_some() {
            return Err(Failure::new(Problem::SignInCodeFormat));
        }
        Ok(code.to_owned())
    }

    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            let code = zeroize::Zeroizing::new(code);
            self.0.submit(&code).await
        })
    }

    fn finished(&self) -> Option<bool> {
        *self.0.outcome.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cancel(&self) {
        let flow = Arc::clone(&self.0);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move { flow.run.close().await });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_on_the_declared_host_is_shown() {
        let host = "auth.example.com";
        let good = "Open https://auth.example.com/device?x=1.";
        assert_eq!(
            address(good, host).as_deref(),
            Some("https://auth.example.com/device?x=1")
        );
        for bad in [
            "http://auth.example.com/device",
            "https://auth.example.com.evil.test/",
            "https://auth.example.com@evil.test/",
            "https://evil.test/https://auth.example.com/",
            "https://auth.example.com:8443/",
        ] {
            assert_eq!(address(bad, host), None, "{bad}");
        }
    }

    #[test]
    fn a_device_code_is_read_beside_the_address_not_inside_it() {
        assert_eq!(device_code("Enter ABCD-1234 there").as_deref(), Some("ABCD-1234"));
        assert_eq!(device_code("https://auth.example.com/?c=ABCD-1234"), None);
        assert_eq!(device_code("Waiting for you"), None);
    }
}
