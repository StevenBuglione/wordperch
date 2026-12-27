use std::path::PathBuf;

use wordperch_manager::Elsewhere;
use wordperch_manager_api::{Agent as _, Answered, Call, Code, Connect, Problem};

use crate::args::AgentWork;
use crate::picture_file::Purpose;
use crate::tell::Teller;

fn kept() -> Result<Elsewhere, Problem> {
    let set = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let config = set("XDG_CONFIG_HOME").or_else(|| set("HOME").map(|home| home.join(".config")));
    config
        .map(|config| Elsewhere::at(config.join("wordperch/agents")))
        .ok_or_else(|| Problem::new(Code::Failed, "HOME doesn't name your home folder."))
}

fn usual_name() -> String {
    let system = rustix::system::uname();
    let computer = system.nodename().to_string_lossy();
    let short: String = computer
        .split('.')
        .next()
        .unwrap_or_default()
        .chars()
        .take(40)
        .collect();
    if short.is_empty() {
        "Agent".to_owned()
    } else {
        format!("Agent on {short}")
    }
}

pub(crate) fn run(work: AgentWork, teller: &Teller) -> Result<Answered, Problem> {
    let agent = kept()?;
    Ok(match work {
        AgentWork::Connect { address, name, no_wait } => {
            let request = Connect {
                address,
                name: name.unwrap_or_else(usual_name),
                waits: !no_wait,
            };
            let mut access = agent.connect(&request, &|need| teller.asks_admin(need))?;
            if access.person.is_none() {
                Purpose::Agent.forget();
            }
            access.person = access.person.as_ref().map(|need| teller.for_admin(need));
            Answered::Agent(access)
        }
        AgentWork::Call {
            address,
            method,
            path,
            body,
        } => {
            let body = body
                .map(|text| serde_json::from_str(&text))
                .transpose()
                .map_err(|error| Problem::new(Code::BadArguments, format!("--body isn't JSON: {error}.")))?;
            Answered::Reply(agent.call(&Call {
                address,
                method,
                path,
                body,
            })?)
        }
        AgentWork::Forget { address } => Answered::Forgotten(agent.forget(&address)?),
    })
}
