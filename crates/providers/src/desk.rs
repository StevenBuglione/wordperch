use std::sync::Arc;

use wordperch_agents::Error;
use wordperch_agents::bridge::{Bridges, PORT};
use wordperch_agents::host::NO_ENGINE;
use wordperch_agents::runtime::AgentRuntime;
use wordperch_harness_api::{ToolServer, Tools};
use wordperch_providers_api::turns::{SERVER, ToolFn, Turn, Turns, Used, short};

use super::task::TaskRequest;
use wordperch_intelligence_api::tasks::model::Part;
use wordperch_intelligence_api::tasks::wire::{Mode, text};

#[derive(Clone)]
enum Reach {
    Nowhere,
    Started(Arc<Bridges>),
    At(String),
}

#[derive(Clone)]
pub struct Desk {
    reach: Reach,
    turns: Arc<dyn Turns>,
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Desk")
    }
}

pub struct Connected {
    pub tools: Tools,
    pub address: String,
    turns: Arc<dyn Turns>,
}

impl std::fmt::Debug for Connected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Connected({})", self.address)
    }
}

impl Connected {
    pub fn server(&self) -> ToolServer<'_> {
        ToolServer {
            url: &self.tools.url,
            token: &self.tools.token,
        }
    }

    pub fn renew(&self) {
        self.turns.renew(&self.tools.token);
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        self.turns.close(&self.tools.token);
    }
}

pub fn sharing(turn: &Turn) -> ToolFn {
    let Some(live) = turn.live.clone() else {
        return Arc::new(|_| {});
    };
    Arc::new(move |used: Used| live.used(&text(&Part::ToolCall(short(used.call)), Mode::Full)))
}

impl Desk {
    pub fn new(runtime: Option<AgentRuntime>, turns: Arc<dyn Turns>) -> Self {
        let reach = runtime.map_or(Reach::Nowhere, |runtime| {
            let answering = Arc::clone(&turns);
            Reach::Started(Arc::new(Bridges::new(
                runtime,
                Arc::new(move |authorization, body| answering.answer(authorization, body)),
            )))
        });
        Self { reach, turns }
    }

    pub fn at(address: &str, turns: Arc<dyn Turns>) -> Self {
        Self {
            reach: Reach::At(address.to_owned()),
            turns,
        }
    }

    pub async fn connect(&self, provider: &str, request: &mut TaskRequest) -> Result<Connected, Error> {
        self.connect_within(provider, request, None).await
    }

    pub async fn connect_within(
        &self,
        provider: &str,
        request: &mut TaskRequest,
        result_bytes: Option<u32>,
    ) -> Result<Connected, Error> {
        let turn = Turn {
            result_bytes,
            ..request.turn()
        };
        let connected = self.take_turn(provider, turn, Arc::clone(&request.on_tool)).await?;
        request.tools.clone_from(&connected.tools.names);
        Ok(connected)
    }

    pub async fn stand_by(&self, provider: &str) {
        if let Reach::Started(bridges) = &self.reach {
            drop(bridges.address(provider).await);
        }
    }

    pub async fn take_turn(&self, provider: &str, turn: Turn, used: ToolFn) -> Result<Connected, Error> {
        let address = match &self.reach {
            Reach::Nowhere => return Err(Error::refused(NO_ENGINE)),
            Reach::Started(bridges) => bridges.address(provider).await?,
            Reach::At(address) => address.clone(),
        };
        let opened = self.turns.open(turn, used);
        Ok(Connected {
            tools: Tools {
                server: SERVER.to_owned(),
                url: format!("http://{address}:{PORT}/mcp"),
                token: opened.token,
                names: opened.names,
            },
            address,
            turns: Arc::clone(&self.turns),
        })
    }
}
