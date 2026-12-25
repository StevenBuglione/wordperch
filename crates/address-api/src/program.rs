use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Phase, Reach, Refusal, Status, Trouble};

pub const PROTOCOL: u32 = 1;
pub const LONGEST_LINE: usize = 2 << 20;
pub const LARGEST_STATE: usize = 1 << 20;
const LONGEST_LINK: usize = 512;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub phase: Phase,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub trouble: Option<Trouble>,
    #[serde(default)]
    pub signed_in_until: Option<i64>,
}

impl fmt::Debug for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Report")
            .field("phase", &self.phase)
            .field("origin", &self.origin)
            .field("trouble", &self.trouble)
            .field("signed_in_until", &self.signed_in_until)
            .finish_non_exhaustive()
    }
}

impl Report {
    pub fn is_sound(&self) -> bool {
        self.link.as_deref().is_none_or(is_link)
            && self.origin.as_deref().is_none_or(is_origin)
            && self.link.is_some() == self.phase.waits_for_person()
            && self.trouble.is_some() == (self.phase == Phase::Trouble)
            && self.phase != Phase::Off
            && (self.phase != Phase::Ready || self.origin.is_some())
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Said {
    Hello { protocol: u32 },
    Now(Report),
    Keep { name: String, value: Option<String> },
    Status,
    Turn { reach: Option<Reach> },
}

impl fmt::Debug for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Hello { .. } => "Hello",
            Self::Now(_) => "Now",
            Self::Keep { .. } => "Keep",
            Self::Status => "Status",
            Self::Turn { .. } => "Turn",
        })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Told {
    Work {
        reach: Reach,
        name: String,
        state: BTreeMap<String, String>,
    },
    Kept {
        name: String,
    },
    Stop {
        forget: bool,
    },
    Status(Status),
    Refused(Refusal),
}

impl fmt::Debug for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Work { .. } => "Work",
            Self::Kept { .. } => "Kept",
            Self::Stop { .. } => "Stop",
            Self::Status(_) => "Status",
            Self::Refused(_) => "Refused",
        })
    }
}

fn host(address: &str) -> Option<(&str, &str)> {
    let rest = address.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    let plain = host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    (plain && !host.starts_with('.') && !host.contains("..")).then_some((host, path))
}

pub fn is_link(link: &str) -> bool {
    link.len() <= LONGEST_LINK
        && host(link)
            .is_some_and(|(host, path)| host == "login.tailscale.com" && path.bytes().all(|b| b.is_ascii_graphic()))
}

pub fn is_origin(origin: &str) -> bool {
    host(origin).is_some_and(|(host, path)| {
        path.is_empty()
            && host
                .strip_suffix(".ts.net")
                .is_some_and(|name| name.split('.').count() == 2 && !name.starts_with('-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_is_only_ever_sent_to_tailscale() {
        assert!(is_link("https://login.tailscale.com/a/1b2c3d4e"));
        assert!(is_link("https://login.tailscale.com/f/serve?node=nABC"));
        for other in [
            "http://login.tailscale.com/a/1",
            "https://login.tailscale.com.example.com/a/1",
            "https://login.tailscale.com@example.com/a/1",
            "https://login.tailscale.com:8443/a/1",
            "https://example.com/login.tailscale.com",
            "https://login.tailscale.com/a/1 2",
            "https://login.tailscale.com/a/\u{1b}[2J",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!is_link(other), "{other:?}");
        }
        assert!(!is_link(&format!("https://login.tailscale.com/{}", "a".repeat(600))));
    }

    #[test]
    fn only_a_tailnet_name_becomes_the_address() {
        assert!(is_origin("https://shelf-k4mq.tail1234.ts.net"));
        for other in [
            "http://shelf-k4mq.tail1234.ts.net",
            "https://shelf-k4mq.tail1234.ts.net/",
            "https://shelf-k4mq.tail1234.ts.net:8443",
            "https://tail1234.ts.net",
            "https://a.shelf.tail1234.ts.net",
            "https://books.example.com",
            "https://ts.net",
            "https://x.ts.net.example.com",
        ] {
            assert!(!is_origin(other), "{other}");
        }
    }

    #[test]
    fn a_report_that_contradicts_itself_is_not_believed() {
        let sound = Report {
            phase: Phase::SignIn,
            link: Some("https://login.tailscale.com/a/1".to_owned()),
            origin: None,
            trouble: None,
            signed_in_until: None,
        };
        assert!(sound.is_sound());
        for report in [
            Report {
                link: None,
                ..sound.clone()
            },
            Report {
                phase: Phase::Certificate,
                ..sound.clone()
            },
            Report {
                phase: Phase::Off,
                link: None,
                ..sound.clone()
            },
            Report {
                phase: Phase::Ready,
                link: None,
                ..sound.clone()
            },
            Report {
                phase: Phase::Trouble,
                link: None,
                ..sound.clone()
            },
            Report {
                trouble: Some(Trouble::SignInEnded),
                ..sound.clone()
            },
        ] {
            assert!(!report.is_sound(), "{report:?}");
        }
    }

    #[test]
    fn the_kept_state_never_shows_in_a_message_about_it() {
        let state = BTreeMap::from([("_machinekey".to_owned(), "secret".to_owned())]);
        let told = Told::Work {
            reach: Reach::Private,
            name: "shelf".to_owned(),
            state,
        };
        let said = Said::Keep {
            name: "_machinekey".to_owned(),
            value: Some("secret".to_owned()),
        };
        assert_eq!(format!("{told:?} {said:?}"), "Work Keep");
    }
    #[test]
    fn printing_how_far_the_address_is_never_shows_the_sign_in_page() {
        let link = "https://sign-in.test/a/made-up-secret";
        let report = Report {
            phase: Phase::SignIn,
            link: Some(link.to_owned()),
            origin: None,
            trouble: None,
            signed_in_until: None,
        };
        let status = Status {
            phase: Phase::SignIn,
            link: Some(link.to_owned()),
            ..Status::default()
        };
        assert!(!format!("{report:?} {status:?}").contains("made-up-secret"));
    }
}
