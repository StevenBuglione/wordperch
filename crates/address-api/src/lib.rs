use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
pub mod program;
pub mod visitor;

use std::fmt::Debug;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const KEPT_FILE: &str = "address.json";
pub const PROGRAM_SOCKET: &str = "program.sock";
pub const VISITOR_SOCKET: &str = "visitors.sock";
pub const WANTED_FILE: &str = "wanted";
pub const WARN_DAYS: i64 = 14;
const DAY: i64 = 86_400;
const PASSES_WITHIN: i64 = 3_600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reach {
    Private,
    Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Off,
    Starting,
    SignIn,
    Approve,
    ApprovePublic,
    Certificate,
    Checking,
    Ready,
    Trouble,
}

impl Phase {
    pub fn percent(self) -> Option<u8> {
        Some(match self {
            Self::Off => 0,
            Self::Starting => 10,
            Self::SignIn => 25,
            Self::Approve => 45,
            Self::ApprovePublic => 55,
            Self::Certificate => 70,
            Self::Checking => 90,
            Self::Ready => 100,
            Self::Trouble => return None,
        })
    }

    pub fn waits_for_person(self) -> bool {
        matches!(self, Self::SignIn | Self::Approve | Self::ApprovePublic)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trouble {
    ServiceUnreachable,
    SignInEnded,
    DeviceRemoved,
    CertificateLimited,
    CertificateFailed,
    NameNotFound,
    ProgramStopped,
    NotKept,
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub available: bool,
    pub own_address: Option<String>,
    pub reach: Option<Reach>,
    pub phase: Phase,
    pub percent: u8,
    pub link: Option<String>,
    pub origin: Option<String>,
    pub trouble: Option<Trouble>,
    pub trouble_since: Option<i64>,
    pub signed_in_until: Option<i64>,
}

impl Debug for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Status")
            .field("reach", &self.reach)
            .field("phase", &self.phase)
            .field("origin", &self.origin)
            .field("trouble", &self.trouble)
            .field("signed_in_until", &self.signed_in_until)
            .finish_non_exhaustive()
    }
}

impl Status {
    pub fn days_left(&self, now: i64) -> Option<i64> {
        self.reach?;
        self.signed_in_until
            .map(|until| until.saturating_sub(now).max(0).div_euclid(DAY))
    }

    pub fn ends_soon(&self, now: i64) -> bool {
        self.ending(now).is_some()
    }

    pub fn ending(&self, now: i64) -> Option<(i64, i64)> {
        self.signed_in_until
            .zip(self.days_left(now))
            .filter(|(until, days)| *until > now && *days < WARN_DAYS)
    }

    pub fn lasting_trouble(&self, now: i64) -> Option<(Trouble, i64)> {
        self.origin.as_ref()?;
        self.trouble.zip(self.trouble_since).filter(|(trouble, since)| {
            matches!(trouble, Trouble::SignInEnded | Trouble::DeviceRemoved) || now - since >= PASSES_WITHIN
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Kept {
    pub reach: Option<Reach>,
    pub name: Option<String>,
    pub origin: Option<String>,
}

impl Kept {
    pub fn read(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    pub fn in_use(&self) -> Option<&str> {
        self.reach?;
        self.origin.as_deref().filter(|origin| program::is_origin(origin))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub folder: PathBuf,
    pub key_file: PathBuf,
    pub own_address: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    Unavailable,
    AddressExists,
    NotKept,
}

pub trait Addresses: Debug + Clone + Send + Sync + 'static {
    fn open(place: Option<Place>) -> Self;
    fn status(&self) -> Status;
    fn turn(&self, reach: Option<Reach>) -> Result<Status, Refusal>;
    fn serve(&self, address_changed: impl Fn() + Send + Sync + 'static) -> impl Future<Output = ()> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_is_announced_from_fourteen_days_before_it_ends() {
        let now = 1_800_000_000;
        let left = |seconds: i64| Status {
            reach: Some(Reach::Private),
            signed_in_until: Some(now + seconds),
            ..Status::default()
        };
        assert!(!left(14 * DAY).ends_soon(now));
        assert!(left(14 * DAY - 1).ends_soon(now));
        assert_eq!(left(-5).days_left(now), Some(0));
        let off = Status {
            reach: None,
            ..left(DAY)
        };
        assert!(!off.ends_soon(now));
        assert!(!Status::default().ends_soon(now));
    }

    #[test]
    fn trouble_that_passes_by_itself_is_told_only_when_it_lasts() {
        let now = 1_800_000_000;
        let in_trouble = |trouble, minutes: i64| Status {
            reach: Some(Reach::Private),
            origin: Some("https://shelf-k4mq.tail1234.ts.net".to_owned()),
            trouble: Some(trouble),
            trouble_since: Some(now - minutes * 60),
            ..Status::default()
        };
        assert_eq!(in_trouble(Trouble::ServiceUnreachable, 59).lasting_trouble(now), None);
        assert!(
            in_trouble(Trouble::ServiceUnreachable, 60)
                .lasting_trouble(now)
                .is_some()
        );
        assert!(in_trouble(Trouble::SignInEnded, 0).lasting_trouble(now).is_some());
        let before_the_first_address = Status {
            origin: None,
            ..in_trouble(Trouble::SignInEnded, 99)
        };
        assert_eq!(before_the_first_address.lasting_trouble(now), None);
    }

    #[test]
    fn a_kept_address_counts_only_while_it_is_on_and_well_formed() {
        let kept = |text: &str| Kept::read(text).and_then(|kept| kept.in_use().map(str::to_owned));
        assert_eq!(
            kept(r#"{"reach":"private","name":"shelf-k4mq","origin":"https://shelf-k4mq.tail1234.ts.net"}"#).as_deref(),
            Some("https://shelf-k4mq.tail1234.ts.net")
        );
        for unused in [
            r#"{"reach":null,"name":"shelf-k4mq","origin":"https://shelf-k4mq.tail1234.ts.net"}"#,
            r#"{"reach":"private","name":"shelf-k4mq","origin":"https://books.example.com"}"#,
            r#"{"reach":"private","name":"shelf-k4mq","origin":null}"#,
            "{",
        ] {
            assert_eq!(kept(unused), None, "{unused}");
        }
    }
}
