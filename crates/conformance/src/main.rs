use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use wordperch_conformance::client::Client;
use wordperch_conformance::compare;
use wordperch_conformance::contract::Contract;
use wordperch_conformance::golden::Recording;
use wordperch_conformance::large::{self, Visit};
use wordperch_conformance::suite::{Context, Scenario, Shared, State, fresh_scenarios, scenarios};
use wordperch_conformance::{Descriptor, age, database, load, repository};

#[derive(Parser)]
#[command(about = "WordPerch's language-neutral conformance suite and comparison runner")]
struct Cli {
    #[arg(long, global = true, default_value = "server.json")]
    descriptor: PathBuf,
    #[arg(long, global = true)]
    contract: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Run {
        #[arg(long)]
        server: Option<String>,
    },
    Compare,
    Load {
        #[arg(long)]
        server: Option<String>,
        #[arg(long, default_value_t = 20)]
        seconds: u64,
        #[arg(long, default_value_t = 8)]
        workers: usize,
    },
    Replay {
        #[arg(long)]
        server: Option<String>,
        #[arg(long, default_value_t = 200)]
        passes: usize,
        #[arg(long)]
        only: Option<String>,
    },
    LargeKavita {
        #[arg(long, default_value_t = 20_000)]
        books: usize,
        #[arg(long, default_value_t = 77)]
        seed: u64,
    },
    LargeLibrary {
        #[arg(long)]
        origin: String,
        #[arg(long)]
        cookie: String,
        #[arg(long, value_enum)]
        path: Option<large::Path>,
        #[arg(long, default_value_t = 10)]
        passes: usize,
        #[arg(long)]
        sizes: bool,
    },
}

fn main() -> ExitCode {
    #[expect(
        deprecated,
        reason = "ring is the provider the workspace allows; the suite shares no code with the server"
    )]
    drop(rustls::crypto::ring::default_provider().install_default());
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            drop(writeln!(std::io::stderr(), "wordperch-conformance: {error:#}"));
            ExitCode::from(2)
        }
    }
}

fn run() -> anyhow::Result<bool> {
    let cli = Cli::parse();
    if let Command::LargeKavita { books, seed } = cli.command {
        large::stand_in(books, seed, |started| writeln!(std::io::stdout(), "{started}"))?;
        return Ok(true);
    }
    let contract = Arc::new(Contract::load(
        &cli.contract
            .unwrap_or_else(|| repository().join("contracts/v2/setup.openapi.json")),
    )?);
    if let Command::LargeLibrary {
        origin,
        cookie,
        path,
        passes,
        sizes,
    } = &cli.command
    {
        let visit = Visit {
            origin,
            cookie,
            contract: &contract,
        };
        return large_library(&visit, *path, *passes, *sizes);
    }
    let descriptor = Descriptor::load(&cli.descriptor)?;
    match cli.command {
        Command::LargeKavita { .. } | Command::LargeLibrary { .. } => Ok(true),
        Command::Run { server } => {
            let server = descriptor.server(server.as_deref())?;
            let client = Client::new(&server.origin, Arc::clone(&contract))?;
            let mut passed = suite(&client, &descriptor, server, &scenarios(), &State::default())?;
            let index = descriptor.servers.iter().position(|s| s.name == server.name);
            if let Some((fresh, server)) = descriptor
                .fresh
                .as_ref()
                .and_then(|f| Some((f, f.servers.get(index?)?)))
            {
                let client = Client::new(&server.origin, Arc::clone(&contract))?;
                let state = State::default();
                state.set("owner", fresh.owner_cookie.clone());
                passed &= suite(&client, &descriptor, server, &fresh_scenarios(), &state)?;
            }
            Ok(passed)
        }
        Command::Compare => {
            anyhow::ensure!(
                descriptor.servers.len() == 2,
                "compare needs a descriptor with two servers (serve.py --pair)"
            );
            let mut passed = compare(&descriptor, &descriptor.servers, &scenarios(), None, &contract)?;
            if let Some(fresh) = &descriptor.fresh {
                anyhow::ensure!(fresh.servers.len() == 2, "the fresh install needs two servers too");
                passed &= compare(
                    &descriptor,
                    &fresh.servers,
                    &fresh_scenarios(),
                    Some(&fresh.owner_cookie),
                    &contract,
                )?;
            }
            Ok(passed)
        }
        Command::Load {
            server,
            seconds,
            workers,
        } => {
            let report = load::run(&descriptor, server.as_deref(), &contract, seconds, workers)?;
            writeln!(std::io::stdout(), "{}", serde_json::to_string_pretty(&report)?)?;
            Ok(report.errors == 0)
        }
        Command::Replay { server, passes, only } => {
            let requests = load::replay(&descriptor, server.as_deref(), &contract, passes, only.as_deref())?;
            writeln!(std::io::stdout(), "{}", serde_json::json!({ "requests": requests }))?;
            Ok(true)
        }
    }
}

fn large_library(visit: &Visit<'_>, path: Option<large::Path>, passes: usize, sizes: bool) -> anyhow::Result<bool> {
    if sizes {
        writeln!(std::io::stdout(), "{}", serde_json::to_string(&visit.sizes()?)?)?;
        return Ok(true);
    }
    if let Some(path) = path {
        let requests = visit.replay(path, passes)?;
        writeln!(std::io::stdout(), "{}", serde_json::json!({ "requests": requests }))?;
        return Ok(true);
    }
    let measured = visit.measure(passes)?;
    writeln!(std::io::stdout(), "{}", serde_json::to_string(&measured)?)?;
    Ok(measured.values().all(large::Measured::within_budget))
}

fn compare(
    descriptor: &Descriptor,
    servers: &[wordperch_conformance::Server],
    scenarios: &[Scenario],
    owner: Option<&String>,
    contract: &Arc<Contract>,
) -> anyhow::Result<bool> {
    let [a, b] = servers else {
        anyhow::bail!("compare needs two servers, not {}", servers.len());
    };
    let client_a = Client::new(&a.origin, Arc::clone(contract))?;
    let client_b = Client::new(&b.origin, Arc::clone(contract))?;
    let mut passed = true;
    let (state_a, state_b, shared) = (State::default(), State::default(), Shared::default());
    if let Some(owner) = owner {
        state_a.set("owner", owner.clone());
        state_b.set("owner", owner.clone());
    }
    let started = std::time::Instant::now();
    for scenario in scenarios {
        age::check(age::since(descriptor.prepared_at), shared.waited(), scenario.name)?;
        for (client, other, server, state) in [(&client_a, &client_b, a, &state_a), (&client_b, &client_a, b, &state_b)]
        {
            client.begin(scenario.name);
            let cx = Context::new(client, descriptor, server, state, &shared, scenario.name).beside(other);
            if let Err(error) = (scenario.run)(&cx) {
                writeln!(
                    std::io::stdout(),
                    "FAIL {} on {}: {error:#}",
                    scenario.name,
                    server.name
                )?;
                passed = false;
            }
        }
    }
    writeln!(
        std::io::stdout(),
        "compare: {} and {}: the scenarios took {} s, {} s of it waiting for new request windows",
        a.name,
        b.name,
        started.elapsed().as_secs(),
        shared.waited().as_secs()
    )?;
    let (differences, problems) = differences((&client_a, a), (&client_b, b))?;
    Ok(passed && differences == 0 && problems == 0)
}

fn differences(
    (client_a, a): (&Client, &wordperch_conformance::Server),
    (client_b, b): (&Client, &wordperch_conformance::Server),
) -> anyhow::Result<(usize, usize)> {
    let run = |client: &Client, server: &wordperch_conformance::Server| -> anyhow::Result<Recording> {
        Ok(Recording {
            server: server.name.clone(),
            exchanges: client.exchanges(),
            database: database::dump(&server.database)?,
        })
    };
    let (run_a, run_b) = (run(client_a, a)?, run(client_b, b)?);
    let differences = compare::recordings(&run_a, &run_b, 5);
    let problems = report_problems(&run_a.exchanges, &a.name)? + report_problems(&run_b.exchanges, &b.name)?;
    for d in &differences {
        writeln!(std::io::stdout(), "DIFF [{}] {}", d.scenario, d.what)?;
    }
    writeln!(
        std::io::stdout(),
        "compare: {} and {}: {} exchanges, {} differences, {} contract problems",
        a.name,
        b.name,
        run_a.exchanges.len(),
        differences.len(),
        problems
    )?;
    Ok((differences.len(), problems))
}

fn suite(
    client: &Client,
    descriptor: &Descriptor,
    server: &wordperch_conformance::Server,
    all: &[Scenario],
    state: &State,
) -> anyhow::Result<bool> {
    let name = &server.name;
    let mut failed = 0;
    let shared = Shared::default();
    for scenario in all {
        client.begin(scenario.name);
        match (scenario.run)(&Context::new(client, descriptor, server, state, &shared, scenario.name)) {
            Ok(()) => {
                let count = client
                    .exchanges()
                    .iter()
                    .filter(|e| e.scenario == scenario.name)
                    .count();
                writeln!(std::io::stdout(), "ok   {} ({count} exchanges)", scenario.name)?;
            }
            Err(error) => {
                failed += 1;
                writeln!(std::io::stdout(), "FAIL {}: {error:#}", scenario.name)?;
            }
        }
    }
    let exchanges = client.exchanges();
    let problems = report_problems(&exchanges, name)?;
    writeln!(
        std::io::stdout(),
        "conformance: {name}: {} of {} scenarios passed, {} exchanges, {problems} contract problems",
        all.len() - failed,
        all.len(),
        exchanges.len()
    )?;
    Ok(failed == 0 && problems == 0)
}

fn report_problems(exchanges: &[wordperch_conformance::client::Exchange], name: &str) -> anyhow::Result<usize> {
    let mut count = 0;
    for exchange in exchanges {
        for problem in &exchange.problems {
            count += 1;
            writeln!(
                std::io::stdout(),
                "CONTRACT [{name}] [{}] {} {}: {problem}",
                exchange.scenario,
                exchange.method,
                exchange.target
            )?;
        }
    }
    Ok(count)
}
