use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;
const LONGEST_NAME: usize = 80;
const ID_LETTERS: usize = 32;
pub const LARGEST_REQUEST: u64 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Asks {
    Look,
    Update,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub format: u32,
    pub id: String,
    pub asks: Asks,
    pub release: Option<String>,
    pub automatic: bool,
}

pub fn is_release(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        && !name.starts_with(['.', '-'])
        && !name.contains("..")
}

impl Request {
    pub fn new(id: String, asks: Asks, release: Option<String>, automatic: bool) -> Self {
        Self {
            format: FORMAT,
            id,
            asks,
            release,
            automatic,
        }
    }

    pub fn read(text: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(text).ok().filter(Self::is_sound)
    }

    fn is_sound(&self) -> bool {
        let named = self.release.as_deref().is_some_and(is_release);
        self.format == FORMAT
            && self.id.len() == ID_LETTERS
            && self.id.bytes().all(|b| b.is_ascii_hexdigit())
            && match self.asks {
                Asks::Look => self.release.is_none() && !self.automatic,
                Asks::Update => named,
                Asks::Back => named && !self.automatic,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Automatic {
    pub on: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn text(release: &str) -> String {
        format!(r#"{{"format":1,"id":"{ID}","asks":"update","release":{release},"automatic":false}}"#)
    }

    #[test]
    fn a_request_names_a_version_and_nothing_else() {
        let read = Request::read(text(r#""0.2.0-9201-0123456789ab""#).as_bytes()).unwrap();
        assert_eq!(read.release.as_deref(), Some("0.2.0-9201-0123456789ab"));
        for forged in [
            r#""/tmp/evil.tar""#,
            r#""../../evil""#,
            r#""0.2.0..""#,
            r#""https://evil.example/bundle""#,
            r#""0.2.0; rm -rf ~""#,
            r#""--unsigned""#,
            r#""""#,
            "null",
            "7",
        ] {
            assert_eq!(Request::read(text(forged).as_bytes()), None, "{forged}");
        }
    }

    #[test]
    fn a_request_with_anything_more_is_refused_whole() {
        let sound = text(r#""0.2.0-9201-0123456789ab""#);
        for extra in [
            r#""file":"/tmp/evil.tar""#,
            r#""address":"https://evil.example""#,
            r#""command":"sh""#,
            r#""unsigned":true"#,
        ] {
            let more = sound.replacen('{', &format!("{{{extra},"), 1);
            assert_eq!(Request::read(more.as_bytes()), None, "{extra}");
        }
        for odd in [
            sound.replace("\"format\":1", "\"format\":2"),
            sound.replace(ID, "../id"),
            sound.replace("\"update\"", "\"install\""),
            sound.replace("\"update\"", "\"look\""),
            sound
                .replace("\"update\"", "\"back\"")
                .replace("\"automatic\":false", "\"automatic\":true"),
            format!("{sound}{sound}"),
            String::new(),
        ] {
            assert_eq!(Request::read(odd.as_bytes()), None, "{odd}");
        }
    }
}
