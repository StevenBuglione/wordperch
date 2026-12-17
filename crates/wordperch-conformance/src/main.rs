//! `wordperch-conformance`: run the suite against a server, compare two servers, or measure one.
//!
//! The servers come from `tests/integration/serve.py`; `tests/integration/conformance.py` runs both together.

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool reports on its own output"
)]

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use serde_json::Value;
use wordperch_conformance::client::Client;
use wordperch_conformance::compare::{self, Ids};
use wordperch_conformance::contract::Contract;
use wordperch_conformance::suite::{Context, Shared, State, scenarios};
use wordperch_conformance::{Descriptor, database, load, repository};

#[derive(Parser)]
#[command(about = "WordPerch's language-neutral conformance suite and comparison runner")]
struct Cli {
    /// The descriptor `tests/integration/serve.py` wrote.
    #[arg(long, global = true, default_value = "server.json")]
    descriptor: PathBuf,
    /// The contract to judge replies by.
    #[arg(long, global = true)]
    contract: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run every scenario against one server; every reply is judged against the contract.
    Run {
        /// The server's name in the descriptor (default: the first).
        #[arg(long)]
        server: Option<String>,
    },
    /// Run every scenario against the descriptor's two servers and compare their replies and databases.
    Compare,
    /// Measure one server under a steady reader load and print the numbers as JSON.
    Load {
        #[arg(long)]
        server: Option<String>,
        #[arg(long, default_value_t = 20)]
        seconds: u64,
        #[arg(long, default_value_t = 8)]
        workers: usize,
    },
}

fn main() -> ExitCode {
    // HTTPS clients use rustls with ring; aws-lc's OpenSSL licence isn't allowed (deny.toml).
    #[expect(
        deprecated,
        reason = "ring has no post-quantum key exchange; aws-lc-rs isn't allowed"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("wordperch-conformance: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> anyhow::Result<bool> {
    let cli = Cli::parse();
    let descriptor = Descriptor::load(&cli.descriptor)?;
    let contract = Arc::new(Contract::load(
        &cli.contract
            .unwrap_or_else(|| repository().join("contracts/v2/setup.openapi.json")),
    )?);
    match cli.command {
        Command::Run { server } => {
            let server = descriptor.server(server.as_deref())?;
            let client = Client::new(&server.origin, Arc::clone(&contract))?;
            Ok(suite(&client, &descriptor, server))
        }
        Command::Compare => {
            anyhow::ensure!(
                descriptor.servers.len() == 2,
                "compare needs a descriptor with two servers (serve.py --pair)"
            );
            let (a, b) = (&descriptor.servers[0], &descriptor.servers[1]);
            let client_a = Client::new(&a.origin, Arc::clone(&contract))?;
            let client_b = Client::new(&b.origin, Arc::clone(&contract))?;
            // Each scenario runs on both servers before the next, so time-dependent state stays close.
            let mut passed = true;
            let (state_a, state_b, shared) = (State::default(), State::default(), Shared::default());
            for scenario in scenarios() {
                for (client, server, state) in [(&client_a, a, &state_a), (&client_b, b, &state_b)] {
                    client.begin(scenario.name);
                    let cx = Context::new(client, &descriptor, server, state, &shared, scenario.name);
                    if let Err(error) = (scenario.run)(&cx) {
                        println!("FAIL {} on {}: {error:#}", scenario.name, server.name);
                        passed = false;
                    }
                }
            }
            let (dump_a, dump_b) = (database::dump(&a.database)?, database::dump(&b.database)?);
            let (exchanges_a, exchanges_b) = (client_a.exchanges(), client_b.exchanges());
            let seen = |exchanges: &[wordperch_conformance::client::Exchange], dump: &database::Dump| {
                let mut out = HashSet::new();
                for e in exchanges {
                    compare::identifiers(&Value::String(e.target.clone()), &mut out);
                    if let Some(body) = &e.body {
                        compare::identifiers(body, &mut out);
                    }
                }
                database::identifiers(dump, &mut out);
                out
            };
            let shared: Arc<HashSet<String>> = Arc::new(
                seen(&exchanges_a, &dump_a)
                    .intersection(&seen(&exchanges_b, &dump_b))
                    .cloned()
                    .collect(),
            );
            let (mut ids_a, mut ids_b) = (Ids::new(Arc::clone(&shared)), Ids::new(shared));
            let mut differences = compare::exchanges(&exchanges_a, &exchanges_b, &mut ids_a, &mut ids_b);
            differences.extend(database::compare(&dump_a, &dump_b, &mut ids_a, &mut ids_b, 5));
            let problems =
                report_problems(&client_a.exchanges(), &a.name) + report_problems(&client_b.exchanges(), &b.name);
            for d in &differences {
                println!("DIFF [{}] {}", d.scenario, d.what);
            }
            println!(
                "compare: {} and {}: {} exchanges, {} differences, {} contract problems",
                a.name,
                b.name,
                client_a.exchanges().len(),
                differences.len(),
                problems
            );
            Ok(passed && differences.is_empty() && problems == 0)
        }
        Command::Load {
            server,
            seconds,
            workers,
        } => {
            let report = load::run(&descriptor, server.as_deref(), &contract, seconds, workers)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(report.errors == 0)
        }
    }
}

fn suite(client: &Client, descriptor: &Descriptor, server: &wordperch_conformance::Server) -> bool {
    let name = &server.name;
    let mut failed = 0;
    let all = scenarios();
    let (state, shared) = (State::default(), Shared::default());
    for scenario in &all {
        client.begin(scenario.name);
        match (scenario.run)(&Context::new(
            client,
            descriptor,
            server,
            &state,
            &shared,
            scenario.name,
        )) {
            Ok(()) => {
                let count = client
                    .exchanges()
                    .iter()
                    .filter(|e| e.scenario == scenario.name)
                    .count();
                println!("ok   {} ({count} exchanges)", scenario.name);
            }
            Err(error) => {
                failed += 1;
                println!("FAIL {}: {error:#}", scenario.name);
            }
        }
    }
    let exchanges = client.exchanges();
    let problems = report_problems(&exchanges, name);
    println!(
        "conformance: {name}: {} of {} scenarios passed, {} exchanges, {problems} contract problems",
        all.len() - failed,
        all.len(),
        exchanges.len()
    );
    failed == 0 && problems == 0
}

fn report_problems(exchanges: &[wordperch_conformance::client::Exchange], name: &str) -> usize {
    let mut count = 0;
    for exchange in exchanges {
        for problem in &exchange.problems {
            count += 1;
            println!(
                "CONTRACT [{name}] [{}] {} {}: {problem}",
                exchange.scenario, exchange.method, exchange.target
            );
        }
    }
    count
}
