use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use wordperch_plugin::manifest;
use wordperch_plugin_cli::catalog::{Listed, document};
use wordperch_plugin_cli::package::{encode, inspect, pack, sha256_hex};
use wordperch_plugin_cli::report_text;

const USAGE: &str = "usage: wordperch-plugin pack [--fixture] [--unchecked] <module.wasm> <plugin.json> <package.wasm>
       wordperch-plugin check [--fixture] <plugin.json, plugin folder or package.wasm>...
       wordperch-plugin catalog <registry name> <catalog.json> <repository>@sha256:<digest>=<package.wasm>...";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |args: &mut Vec<String>, name: &str| {
        let found = args.iter().position(|a| a == name);
        found.map(|at| args.remove(at)).is_some()
    };
    let command = if args.is_empty() { String::new() } else { args.remove(0) };
    let outcome = match command.as_str() {
        "pack" => {
            let fixture = flag(&mut args, "--fixture");
            let unchecked = flag(&mut args, "--unchecked");
            match args.as_slice() {
                [module, manifest, out] => Ok(run_pack(module, manifest, out, fixture, unchecked)),
                _ => Err(Usage),
            }
        }
        "check" => {
            let fixture = flag(&mut args, "--fixture");
            if args.is_empty() {
                Err(Usage)
            } else {
                Ok(run_check(&args, fixture))
            }
        }
        "catalog" => match args.as_slice() {
            [name, out, packages @ ..] if !packages.is_empty() => Ok(run_catalog(name, out, packages)),
            _ => Err(Usage),
        },
        _ => Err(Usage),
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(Usage) => {
            complain(format_args!("{USAGE}"));
            ExitCode::from(2)
        }
    }
}

struct Usage;

fn say(line: std::fmt::Arguments<'_>) {
    drop(writeln!(io::stdout(), "{line}"));
}

fn complain(line: std::fmt::Arguments<'_>) {
    drop(writeln!(io::stderr(), "{line}"));
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{path}: {error}"))
}

fn or_refuse<T>(path: &str, result: Result<T, Vec<String>>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(problems) => {
            let report = manifest::Report {
                problems,
                advice: Vec::new(),
            };
            complain(format_args!("{}", report_text(path, &report)));
            None
        }
    }
}

fn run_pack(module: &str, manifest: &str, out: &str, fixture: bool, unchecked: bool) -> bool {
    let inputs = read(module).and_then(|wasm| {
        let json = fs::read_to_string(manifest).map_err(|error| format!("{manifest}: {error}"))?;
        Ok((wasm, json))
    });
    let Some((wasm, json)) = or_refuse(module, inputs.map_err(|e| vec![e])) else {
        return false;
    };
    let packed = if unchecked {
        encode(&wasm, &json).inspect(|package| {
            for problem in inspect(package, fixture).report.problems {
                say(format_args!("{out}: the server will refuse it: {problem}"));
            }
        })
    } else {
        pack(&wasm, &json, fixture)
    };
    let Some(package) = or_refuse(out, packed) else {
        return false;
    };
    if let Err(error) = fs::write(out, &package) {
        complain(format_args!("{out}: {error}"));
        return false;
    }
    say(format_args!(
        "packed {out}: {} bytes, sha256 {}",
        package.len(),
        sha256_hex(&package)
    ));
    true
}

fn run_check(targets: &[String], fixture: bool) -> bool {
    let mut all_ok = true;
    for target in targets {
        let path = Path::new(target);
        let file = if path.is_dir() {
            path.join("plugin.json")
        } else {
            path.to_path_buf()
        };
        let shown = file.display().to_string();
        let report = match fs::read(&file) {
            Err(error) => manifest::Report {
                problems: vec![error.to_string()],
                advice: Vec::new(),
            },
            Ok(bytes) if bytes.starts_with(b"\0asm") => inspect(&bytes, fixture).report,
            Ok(bytes) => manifest::check(&String::from_utf8_lossy(&bytes)).1,
        };
        all_ok &= report.ok();
        say(format_args!("{}", report_text(&shown, &report)));
    }
    all_ok
}

fn run_catalog(name: &str, out: &str, packages: &[String]) -> bool {
    let mut entries = Vec::new();
    for text in packages {
        let read = Listed::read(text).and_then(|listed| Ok((read(&listed.file)?, listed)));
        let Some((package, listed)) = or_refuse(text, read.map_err(|e| vec![e])) else {
            return false;
        };
        let Some(entry) = or_refuse(&listed.file, listed.entry(&package)) else {
            return false;
        };
        entries.push(entry);
    }
    if let Err(error) = fs::write(out, document(name, &entries)) {
        complain(format_args!("{out}: {error}"));
        return false;
    }
    say(format_args!("wrote {out}: {} packages", entries.len()));
    true
}
