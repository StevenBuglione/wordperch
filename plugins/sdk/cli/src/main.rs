//! `wordperch-plugin`: packs, checks and signs WordPerch plugin packages (#269), and makes signing keys.
//!
//!   wordperch-plugin pack [--fixture] [--unchecked] <module.wasm> <plugin.json> <package.wasm>
//!       Makes a package: the module `cargo build --release --target wasm32-unknown-unknown` made (or a component) as a
//!       component, with plugin.json in its `wordperch-plugin` section. Refuses anything the server would refuse;
//!       `--unchecked` writes it anyway and prints what the server will refuse, for fixtures that test the refusal.
//!   wordperch-plugin check [--fixture] <plugin.json, plugin folder or package.wasm>...
//!       Checks manifests and packages with the server's rules and the kit's advice.
//!   wordperch-plugin keygen <private-key-file>
//!       Makes an ed25519 key pair for a registry, as `tools/plugins/SignPluginPackage.java keygen` does.
//!   wordperch-plugin sign [--any-file] <private-key-file> <package.wasm>
//!       Prints the package's `package` and `signature` index entry fields. Checks the package first.
//!
//! `--fixture` allows the `testing` import, which only the server's own test fixtures may use. Exits 0 when all is
//! well, 1 when something was refused, 2 for a usage mistake.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::ExitCode;

use wordperch_plugin::manifest;
use wordperch_plugin_cli::keys::SigningKey;
use wordperch_plugin_cli::package::{encode, inspect, pack};
use wordperch_plugin_cli::report_text;

const USAGE: &str = "usage: wordperch-plugin pack [--fixture] [--unchecked] <module.wasm> <plugin.json> <package.wasm>
       wordperch-plugin check [--fixture] <plugin.json, plugin folder or package.wasm>...
       wordperch-plugin keygen <private-key-file>
       wordperch-plugin sign [--any-file] <private-key-file> <package.wasm>";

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
                [module, manifest, out] => run_pack(module, manifest, out, fixture, unchecked),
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
        "keygen" => match args.as_slice() {
            [file] => run_keygen(file),
            _ => Err(Usage),
        },
        "sign" => {
            let any = flag(&mut args, "--any-file");
            match args.as_slice() {
                [key, package] => run_sign(key, package, any),
                _ => Err(Usage),
            }
        }
        _ => Err(Usage),
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(Usage) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

struct Usage;

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{path}: {error}"))
}

/// Prints `problems` as a refusal of `path`, or returns the value.
fn or_refuse<T>(path: &str, result: Result<T, Vec<String>>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(problems) => {
            let report = manifest::Report {
                problems,
                advice: Vec::new(),
            };
            eprintln!("{}", report_text(path, &report));
            None
        }
    }
}

fn run_pack(module: &str, manifest: &str, out: &str, fixture: bool, unchecked: bool) -> Result<bool, Usage> {
    let inputs = read(module).and_then(|wasm| {
        let json = fs::read_to_string(manifest).map_err(|error| format!("{manifest}: {error}"))?;
        Ok((wasm, json))
    });
    let Some((wasm, json)) = or_refuse(module, inputs.map_err(|e| vec![e])) else {
        return Ok(false);
    };
    let packed = if unchecked {
        encode(&wasm, &json).inspect(|package| {
            for problem in inspect(package, fixture).report.problems {
                println!("{out}: the server will refuse it: {problem}");
            }
        })
    } else {
        pack(&wasm, &json, fixture)
    };
    let Some(package) = or_refuse(out, packed) else {
        return Ok(false);
    };
    if let Err(error) = fs::write(out, &package) {
        eprintln!("{out}: {error}");
        return Ok(false);
    }
    println!(
        "packed {out}: {} bytes, sha256 {}",
        package.len(),
        wordperch_plugin_cli::keys::sha256_hex(&package)
    );
    Ok(true)
}

/// Checks each target: a package, a manifest, or a folder with a `plugin.json`.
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
        println!("{}", report_text(&shown, &report));
    }
    all_ok
}

fn run_keygen(file: &str) -> Result<bool, Usage> {
    let key = match SigningKey::generate() {
        Ok(key) => key,
        Err(error) => {
            eprintln!("{error}");
            return Ok(false);
        }
    };
    // Owner-only, and never over an existing key.
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
        .and_then(|mut out| out.write_all(key.file_text().as_bytes()));
    if let Err(error) = written {
        let reason = if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{file} already exists; not overwriting a key.")
        } else {
            format!("{file}: {error}")
        };
        eprintln!("{reason}");
        return Ok(false);
    }
    println!("Public key (add this in Admin): {}", key.public_base64());
    println!("Key id: {}", key.key_id());
    println!("Keep {file} private. Anyone with it can sign packages as you.");
    Ok(true)
}

fn run_sign(key_file: &str, package: &str, any_file: bool) -> Result<bool, Usage> {
    let key = fs::read_to_string(key_file)
        .map_err(|error| format!("{key_file}: {error}"))
        .and_then(|text| SigningKey::read(&text, key_file));
    let Some(key) = or_refuse(key_file, key.map_err(|e| vec![e])) else {
        return Ok(false);
    };
    let Some(bytes) = or_refuse(package, read(package).map_err(|e| vec![e])) else {
        return Ok(false);
    };
    if !any_file {
        let report = inspect(&bytes, false).report;
        if !report.ok() {
            eprintln!("{}", report_text(package, &report));
            eprintln!("Not signed: the server would refuse this package. --any-file signs any file.");
            return Ok(false);
        }
    }
    let name = Path::new(package)
        .file_name()
        .map_or_else(|| package.into(), |n| n.to_string_lossy().into_owned());
    println!("{}", key.sign(&bytes).index_lines(&name));
    Ok(true)
}
