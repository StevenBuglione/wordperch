use serde::Deserialize;
use wordperch_manager_api::{Code, Connection, Note, Problem, Service};

use crate::install::note;
use crate::{Host, Installer, SERVICE};

const LONGEST: usize = 2048;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Made {
    link: String,
    needs_owner: bool,
    expires_at: Option<i64>,
}

impl<H: Host> Installer<H> {
    pub(crate) fn make_link(&self) -> Result<Connection, Problem> {
        let (run, _lock) = self.server_command(&["admin".into(), "link".into()])?;
        let refused = |why: &str| Problem::new(Code::Failed, format!("The server couldn't make a link: {why}."));
        let said = self
            .host
            .server(&run)
            .map_err(|why| refused(why.trim_end_matches('.')))?;
        let made: Made = serde_json::from_str(&said).map_err(|_| refused("its answer can't be read"))?;
        let phone = phone_reads(&made.link);
        let mut notes = Vec::new();
        if made.needs_owner {
            notes.push(note(
                "The link holds a one-time code. Whoever opens it first owns this server, so share it with nobody else and don't save it. It works once, for 15 minutes.",
                Some("wordperch connect"),
                true,
            ));
        }
        if !phone {
            notes.push(why_no_phone(&made.link));
        }
        if self.host.state(SERVICE) != Service::Running {
            notes.push(note(
                "The server isn't running, so the link doesn't work yet.",
                Some("wordperch start"),
                false,
            ));
        }
        Ok(Connection {
            link: made.link,
            needs_owner: made.needs_owner,
            expires_at: made.expires_at,
            phone,
            notes,
        })
    }
}

fn why_no_phone(link: &str) -> Note {
    let why = if link.starts_with("https://") {
        "The phone app can't read this server's address, so there is no QR code. The address may hold only letters, digits, dots and hyphens, and its path only letters, digits, hyphens and underscores."
    } else {
        "The phone app needs a secure address, one that starts with https. This server doesn't have one yet, so there is no QR code. Open the link in a browser on this computer."
    };
    note(why, None, true)
}

pub(crate) fn phone_reads(link: &str) -> bool {
    let address = link.split_once('#').map_or(link, |(address, _)| address);
    let Some((host, path)) = address
        .strip_prefix("https://")
        .and_then(|rest| rest.strip_suffix("/reader/"))
        .map(|server| {
            server
                .split_once('/')
                .map_or((server, None), |(host, path)| (host, Some(path)))
        })
    else {
        return false;
    };
    let only = |text: &str, extra: &[u8]| {
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
    };
    link.len() <= LONGEST && only(host, b".-:") && path.is_none_or(|path| path.split('/').all(|part| only(part, b"-_")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Shared {
        link: String,
    }

    #[test]
    fn the_app_reads_every_link_both_sides_agreed_on() {
        let shared: Vec<Shared> =
            serde_json::from_str(include_str!("../../../tests/fixtures/server-links.json")).unwrap();
        assert!(shared.len() > 3);
        for example in shared {
            assert!(phone_reads(&example.link), "{}", example.link);
        }
    }

    #[test]
    fn an_address_the_app_refuses_gets_no_picture() {
        for link in [
            "http://books.example.com/reader/",
            "http://localhost:8785/reader/#/setup?code=x",
            "https:///reader/",
            "https://ada@books.example.com/reader/",
            "https://books.example.com/v1.2/reader/",
            "https://books.example.com/my%20books/reader/",
            "https://books.example.com//reader/",
            "https://books.example.com/",
        ] {
            assert!(!phone_reads(link), "{link}");
        }
        assert!(!phone_reads(&format!("https://{}/reader/", "a".repeat(LONGEST))));
    }
}
