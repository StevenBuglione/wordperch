mod talk;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wordperch_manager_api::{Agent, AgentAccess, Call, Code, Connect, Forgotten, Need, Problem, ServerReply};

use crate::files::{private_folder, read_record, remove_file, write_record};
use crate::host::{Host as _, System};
use crate::record::unreadable;
use crate::{failed, now};
use talk::{Reply, Talk};

const LOOK_AGAIN: Duration = Duration::from_secs(2);
const LONGEST_NAME: usize = 60;
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
const REASON: &str = "Let this agent look after your server. Open the link in WordPerch as an admin, check the agent's name and what it can do, and approve it. The link works for ten minutes.";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    id: String,
    code: String,
    proof: String,
    expires_at: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    secret: String,
    ends_at: Option<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    server: String,
    name: String,
    asked: Option<Asked>,
    key: Option<Key>,
}

#[derive(Deserialize)]
struct Given {
    key: GivenKey,
    secret: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GivenKey {
    expires_at: Option<i64>,
}

#[derive(Debug)]
pub struct Elsewhere {
    folder: PathBuf,
}

fn server(address: &str) -> Result<String, Problem> {
    let plain = reqwest::Url::parse(address).ok().filter(|url| {
        let here = ["127.0.0.1", "localhost", "[::1]"].contains(&url.host_str().unwrap_or_default());
        (url.scheme() == "https" || (url.scheme() == "http" && here))
            && url.username().is_empty()
            && url.password().is_none()
            && ["/", "/reader", "/reader/"].contains(&url.path())
            && url.query().is_none()
            && url.fragment().is_none()
    });
    plain.map(|url| url.origin().ascii_serialization()).ok_or_else(|| {
        Problem::new(Code::AddressRefused, "That isn't the address of a WordPerch server.")
            .because("It must start with https:// and hold only a name and perhaps a port. Without https, only a server on this computer is taken.")
    })
}

fn silent(server: &str, why: &str, code: Code) -> Problem {
    Problem::new(code, format!("{server} {why}."))
}

impl Elsewhere {
    pub const fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn file(&self, server: &str) -> PathBuf {
        let name: String = server
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' })
            .collect();
        self.folder.join(format!("{name}.json"))
    }

    fn held(&self, server: &str) -> Result<Option<Held>, Problem> {
        let file = self.file(server);
        let held: Option<Held> = read_record(&file).map_err(|error| unreadable(&file.display().to_string(), &error))?;
        Ok(held.filter(|held| held.server == server))
    }

    fn keep(&self, held: &Held) -> Result<(), Problem> {
        let made = self.folder.parent().map_or(Ok(()), std::fs::create_dir_all);
        made.and_then(|()| private_folder(&self.folder))
            .and_then(|()| write_record(&self.file(&held.server), held))
            .map_err(|error| failed("save the agent's access", &error))
    }

    fn not_connected(server: &str) -> Problem {
        Problem::new(
            Code::AgentNotConnected,
            format!("This computer has no access to {server}."),
        )
        .fixed_by(format!("wordperch agent connect {server}"))
    }

    fn unanswered(server: &str) -> Problem {
        Problem::new(
            Code::AgentUnanswered,
            format!("Nobody approved this agent on {server}."),
        )
        .fixed_by(format!("wordperch agent connect {server}"))
    }

    fn ended(server: &str) -> Problem {
        Problem::new(Code::AgentAccessEnded, format!("The access to {server} has ended."))
            .fixed_by(format!("wordperch agent connect {server}"))
    }

    fn ask(&self, talk: &Talk, server: &str, name: &str) -> Result<Held, Problem> {
        let reply = talk.send("POST", "/api/v2/agent-requests", None, Some(&json!({ "name": name })))?;
        let asked: Asked = reply.read(server, 201)?;
        let held = Held {
            server: server.to_owned(),
            name: name.to_owned(),
            asked: Some(asked),
            key: None,
        };
        self.keep(&held)?;
        Ok(held)
    }

    fn need(server: &str, asked: &Asked) -> Need {
        let link = format!("{server}/reader/#/agent?code={}", asked.code);
        Need {
            reason: REASON.to_owned(),
            phone: false,
            link,
            code: Some(asked.code.clone()),
            holds_code: false,
            expires_at: Some(asked.expires_at),
            qr: None,
            qr_picture: None,
        }
    }

    fn fetch(&self, talk: &Talk, held: &mut Held) -> Result<bool, Problem> {
        let Some(asked) = &held.asked else {
            return Ok(held.key.is_some());
        };
        let path = format!("/api/v2/agent-requests/{}/exchange", asked.id);
        let reply = talk.send("POST", &path, None, Some(&json!({ "proof": asked.proof })))?;
        match (reply.status, reply.code()) {
            (409, _) => Ok(false),
            (403, Some("agent_request_refused")) => {
                self.drop_file(&held.server)?;
                Err(Problem::new(
                    Code::AgentRefused,
                    format!("An admin of {} refused this agent.", held.server),
                ))
            }
            (404, _) => {
                held.asked = None;
                Ok(false)
            }
            _ => {
                let given: Given = reply.read(&held.server, 200)?;
                held.asked = None;
                held.key = Some(Key {
                    secret: given.secret,
                    ends_at: given.key.expires_at,
                });
                self.keep(held)?;
                Ok(true)
            }
        }
    }

    fn drop_file(&self, server: &str) -> Result<(), Problem> {
        remove_file(&self.file(server)).map_err(|error| failed("remove the agent's access", &error))
    }

    fn still_works(talk: &Talk, held: &Held) -> Result<bool, Problem> {
        let Some(key) = &held.key else { return Ok(false) };
        if key.ends_at.is_some_and(|ends| ends <= now()) {
            return Ok(false);
        }
        let reply = talk.send("GET", "/api/v2/admin/overview", Some(&key.secret), None)?;
        Ok(reply.status != 401)
    }
}

fn inside(server: &str, path: &str) -> bool {
    let is_plain = path.starts_with('/') && !path.contains(['\\', '#']) && !path.contains(char::is_whitespace);
    is_plain
        && reqwest::Url::parse(&format!("{server}{path}"))
            .is_ok_and(|url| url.origin().ascii_serialization() == server && url.path().starts_with("/api/v2/"))
}

fn shown(held: &Held, person: Option<Need>) -> AgentAccess {
    AgentAccess {
        server: held.server.clone(),
        name: held.name.clone(),
        approved: held.key.is_some(),
        ends_at: held.key.as_ref().and_then(|key| key.ends_at),
        person,
    }
}

fn named(name: &str) -> Result<&str, Problem> {
    let name = name.trim();
    if (1..=LONGEST_NAME).contains(&name.encode_utf16().count()) && !name.chars().any(char::is_control) {
        Ok(name)
    } else {
        Err(Problem::new(
            Code::BadArguments,
            format!("An agent's name has 1 to {LONGEST_NAME} characters."),
        ))
    }
}

impl Agent for Elsewhere {
    fn connect(&self, request: &Connect, needs: &dyn Fn(&Need)) -> Result<AgentAccess, Problem> {
        let server = server(&request.address)?;
        let name = named(&request.name)?;
        let talk = Talk::with(&server)?;
        let mut held = match self.held(&server)? {
            Some(held) if Self::still_works(&talk, &held)? => return Ok(shown(&held, None)),
            Some(held) if held.asked.is_some() => held,
            _ => self.ask(&talk, &server, name)?,
        };
        let mut told = false;
        loop {
            if self.fetch(&talk, &mut held)? {
                return Ok(shown(&held, None));
            }
            if held.asked.as_ref().is_none_or(|asked| asked.expires_at <= now()) {
                self.drop_file(&server)?;
                held = (!told)
                    .then(|| self.ask(&talk, &server, name))
                    .ok_or_else(|| Self::unanswered(&server))??;
            }
            let need = held.asked.as_ref().map(|asked| Self::need(&server, asked));
            if !request.waits {
                return Ok(shown(&held, need));
            }
            if let Some(need) = need.filter(|_| !told) {
                needs(&need);
                told = true;
            }
            System.pause(LOOK_AGAIN);
        }
    }

    fn call(&self, call: &Call) -> Result<ServerReply, Problem> {
        let server = server(&call.address)?;
        let method = call.method.to_ascii_uppercase();
        if !inside(&server, &call.path) || !METHODS.contains(&method.as_str()) {
            return Err(Problem::new(
                Code::BadArguments,
                "Give a method such as GET and a path that starts with /api/v2/.",
            ));
        }
        let held = self.held(&server)?.ok_or_else(|| Self::not_connected(&server))?;
        let key = held.key.as_ref().ok_or_else(|| Self::not_connected(&server))?;
        let reply = Talk::with(&server)?.send(&method, &call.path, Some(&key.secret), call.body.as_ref())?;
        match reply.status {
            200..=299 => Ok(ServerReply {
                status: reply.status,
                reply: reply.body,
            }),
            401 if reply.code() == Some("api_key_invalid") => Err(Self::ended(&server)),
            status => Err(Problem::new(
                Code::AgentCallRefused,
                format!(
                    "{server} answered {status}{}.",
                    reply.code().map_or_default(|code| format!(" {code}"))
                ),
            )),
        }
    }

    fn forget(&self, address: &str) -> Result<Forgotten, Problem> {
        let server = server(address)?;
        let forgotten = Path::exists(&self.file(&server));
        self.drop_file(&server)?;
        Ok(Forgotten { server, forgotten })
    }
}

impl Reply {
    fn code(&self) -> Option<&str> {
        self.body.get("code").and_then(Value::as_str)
    }

    fn read<T: serde::de::DeserializeOwned>(self, server: &str, wanted: u16) -> Result<T, Problem> {
        if self.status == 429 || self.status == 503 {
            return Err(silent(
                server,
                "is busy. Try again in a few minutes",
                Code::AgentCallRefused,
            ));
        }
        if let Some(code) = self.code().filter(|_| self.status != wanted) {
            return Err(Problem::new(
                Code::AgentCallRefused,
                format!("{server} answered {} {code}.", self.status),
            ));
        }
        let read = (self.status == wanted)
            .then(|| serde_json::from_value(self.body).ok())
            .flatten();
        read.ok_or_else(|| {
            silent(
                server,
                "isn't a WordPerch server that takes agents",
                Code::AddressElsewhere,
            )
            .because("It answered something else. Check the address, and whether the server is up to date.")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_only_goes_to_a_secure_address_or_this_computer() {
        for (given, taken) in [
            ("https://books.example.com", "https://books.example.com"),
            (
                "https://books.example.com:8443/reader/",
                "https://books.example.com:8443",
            ),
            ("http://127.0.0.1:8785/", "http://127.0.0.1:8785"),
            ("http://localhost:8785/reader", "http://localhost:8785"),
        ] {
            assert_eq!(server(given).unwrap(), taken);
        }
        for refused in [
            "http://books.example.com",
            "http://127.0.0.1.example.com",
            "https://ada:secret@books.example.com",
            "https://books.example.com/other",
            "https://books.example.com/?x=1",
            "file:///etc/passwd",
            "books.example.com",
        ] {
            let problem = server(refused).unwrap_err();
            assert_eq!(problem.code, Code::AddressRefused, "{refused}");
            assert!(!problem.message.contains("secret"));
        }
    }

    #[test]
    fn a_call_stays_inside_the_servers_own_interface() {
        let folder = tempfile::tempdir().unwrap();
        let elsewhere = Elsewhere::at(folder.path().join("agents"));
        let call = |method: &str, path: &str| {
            let call = Call {
                address: "https://books.example.com".to_owned(),
                method: method.to_owned(),
                path: path.to_owned(),
                body: None,
            };
            elsewhere.call(&call).unwrap_err().code
        };
        for path in [
            "/reader/",
            "api/v2/me",
            "/api/v2/../x",
            "/api/v2/%2e%2e/x",
            "/api/v2/a b",
            "//evil/api/v2/",
            "/api/v2/a#b",
        ] {
            assert_eq!(call("GET", path), Code::BadArguments, "{path}");
        }
        assert_eq!(call("CONNECT", "/api/v2/admin/overview"), Code::BadArguments);
        assert_eq!(call("get", "/api/v2/admin/overview"), Code::AgentNotConnected);
    }

    #[test]
    fn access_is_kept_where_only_this_person_reads_it_and_forgotten() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let elsewhere = Elsewhere::at(folder.path().join("config/agents"));
        let held = |server: &str| Held {
            server: server.to_owned(),
            name: "Agent".to_owned(),
            asked: None,
            key: Some(Key {
                secret: "s".to_owned(),
                ends_at: None,
            }),
        };
        elsewhere.keep(&held("https://a.example.com")).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&elsewhere.file("https://a.example.com")), 0o600);
        assert_eq!(mode(&elsewhere.folder), 0o700);
        assert!(elsewhere.held("https://b.example.com").unwrap().is_none());
        assert!(elsewhere.forget("https://a.example.com").unwrap().forgotten);
        assert!(!elsewhere.forget("https://a.example.com").unwrap().forgotten);
    }
}
