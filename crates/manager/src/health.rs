use std::time::Duration;

use serde::Deserialize;

use crate::bundle::sha256;

const CONNECT: Duration = Duration::from_secs(2);
const ANSWER: Duration = Duration::from_secs(10);
const LONGEST_RELEASE: usize = 64 * 1024;
const KAVITA: [&str; 3] = [
    "http://127.0.0.1:5000",
    "http://kavita:5000",
    "http://kavita.local:5000",
];
const LARGEST: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub base: String,
    pub version: String,
    pub build: u32,
    pub page: Option<(String, String)>,
}

#[derive(Deserialize)]
struct Answered {
    version: String,
    build: i64,
}

pub(crate) fn check(expected: &Expected) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(ask(expected))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Unknown,
    Closed,
    Silent,
    Elsewhere,
    Certificate(&'static str),
    Untrusted,
}

impl Reach {
    pub(crate) fn of(error: &reqwest::Error) -> Self {
        let mut said = String::new();
        let mut cause: Option<&dyn std::error::Error> = Some(error);
        while let Some(error) = cause {
            said.push_str(&error.to_string());
            said.push(' ');
            cause = error.source();
        }
        Self::named(&said)
    }

    fn named(said: &str) -> Self {
        let has = |word: &str| said.contains(word);
        match wordperch_signals::fault::of(said).as_str() {
            "name_not_found" => Self::Unknown,
            "connection_refused" => Self::Closed,
            "certificate_refused" if has("Expired") || has("expired") => {
                Self::Certificate("has a certificate that is out of date")
            }
            "certificate_refused" if has("NotValidForName") || has("not valid for name") => {
                Self::Certificate("has a certificate for another name")
            }
            "certificate_refused" => Self::Untrusted,
            _ => Self::Silent,
        }
    }
}

pub(crate) fn reach(expected: &Expected) -> Result<(), Reach> {
    let release = answered(&expected.base)?;
    let same = release.version == expected.version && release.build == i64::from(expected.build);
    if same { Ok(()) } else { Err(Reach::Elsewhere) }
}

pub(crate) fn served(base: &str) -> Option<(String, i64)> {
    answered(base).ok().map(|release| (release.version, release.build))
}

fn answered(base: &str) -> Result<Answered, Reach> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Reach::Silent)?;
    runtime.block_on(async {
        let client = wordperch_net::client(CONNECT, ANSWER).ok_or(Reach::Silent)?;
        let address = format!("{base}/api/v2/release");
        let mut answer = client.get(address).send().await.map_err(|error| Reach::of(&error))?;
        let mut body = Vec::new();
        while let Some(part) = answer.chunk().await.map_err(|error| Reach::of(&error))? {
            body.extend_from_slice(&part);
            if body.len() > LONGEST_RELEASE {
                return Err(Reach::Elsewhere);
            }
        }
        serde_json::from_slice(&body).map_err(|_| Reach::Elsewhere)
    })
}

pub(crate) fn kavita() -> Option<String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let found = runtime.block_on(first_kavita(&KAVITA));
    runtime.shutdown_background();
    found
}

async fn first_kavita(places: &[&str]) -> Option<String> {
    let client = wordperch_net::client(CONNECT, CONNECT)?;
    for place in places {
        let Ok(mut answer) = client.get(*place).send().await else {
            continue;
        };
        let mut page = Vec::new();
        while let Ok(Some(part)) = answer.chunk().await {
            page.extend_from_slice(&part);
            if page.len() > LONGEST_RELEASE {
                break;
            }
        }
        if String::from_utf8_lossy(&page).contains("<title>Kavita</title>") {
            return Some((*place).to_owned());
        }
    }
    None
}

async fn ask(expected: &Expected) -> Result<(), String> {
    let client = wordperch_net::client(CONNECT, ANSWER).ok_or("the readiness check couldn't be set up")?;
    let get = async |path: &str| -> Result<Vec<u8>, String> {
        let mut answer = client
            .get(format!("{}{path}", expected.base))
            .send()
            .await
            .map_err(|_| "it doesn't answer yet".to_owned())?;
        if !answer.status().is_success() {
            return Err(format!("{path} answers {}", answer.status().as_u16()));
        }
        let mut body = Vec::new();
        while let Some(part) = answer
            .chunk()
            .await
            .map_err(|_| "its answer stopped early".to_owned())?
        {
            body.extend_from_slice(&part);
            if body.len() > LARGEST {
                return Err(format!("{path} is too large"));
            }
        }
        Ok(body)
    };
    get("/health/ready").await?;
    let release: Answered =
        serde_json::from_slice(&get("/api/v2/release").await?).map_err(|_| "it doesn't say its version".to_owned())?;
    if release.version != expected.version || release.build != i64::from(expected.build) {
        return Err(format!(
            "WordPerch {} build {} answers instead",
            release.version, release.build
        ));
    }
    if let Some((name, digest)) = &expected.page
        && sha256(&get(&format!("/reader/{name}")).await?) != *digest
    {
        return Err("its web reader isn't the one from this version".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    use rustls::CertificateError;
    use rustls::pki_types::{ServerName, UnixTime};

    use super::*;

    fn expected(base: String) -> Expected {
        Expected {
            base,
            version: "1.2.0".to_owned(),
            build: 7,
            page: None,
        }
    }

    fn answering(body: &str) -> Result<(), Reach> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let answer = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len());
        let server = std::thread::spawn(move || {
            let (mut caller, _) = listener.accept().unwrap();
            let mut asked = [0; 1024];
            assert!(caller.read(&mut asked).unwrap() > 0);
            drop(caller.write_all(answer.as_bytes()));
        });
        let reached = reach(&expected(base));
        server.join().unwrap();
        reached
    }

    #[test]
    fn only_this_server_counts_as_reached() {
        assert_eq!(answering(r#"{"version":"1.2.0","build":7}"#), Ok(()));
        assert_eq!(answering(r#"{"version":"1.2.0","build":6}"#), Err(Reach::Elsewhere));
        assert_eq!(answering("<html>Router</html>"), Err(Reach::Elsewhere));
        assert_eq!(answering(&"x".repeat(2 * LONGEST_RELEASE)), Err(Reach::Elsewhere));
    }

    #[test]
    fn a_closed_port_is_told_apart() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(reach(&expected(base)), Err(Reach::Closed));
    }

    #[test]
    fn a_refused_certificate_says_why() {
        let at = |seconds| UnixTime::since_unix_epoch(Duration::from_secs(seconds));
        let expired = CertificateError::ExpiredContext {
            time: at(200),
            not_after: at(100),
        };
        let another = CertificateError::NotValidForNameContext {
            expected: ServerName::try_from("books.example.com").unwrap(),
            presented: vec!["DnsName(\"other.example.com\")".to_owned()],
        };
        let named = |error| {
            Reach::named(&format!(
                "error sending request {}",
                rustls::Error::InvalidCertificate(error)
            ))
        };
        for error in [expired, CertificateError::Expired] {
            assert!(matches!(named(error), Reach::Certificate(why) if why.contains("out of date")));
        }
        for error in [another, CertificateError::NotValidForName] {
            assert!(matches!(named(error), Reach::Certificate(why) if why.contains("another name")));
        }
        assert_eq!(named(CertificateError::UnknownIssuer), Reach::Untrusted);
    }
}
