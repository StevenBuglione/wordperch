use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use wordperch_plugin::manifest;
use wordperch_plugin_cli::catalog::{Listed, document};
use wordperch_plugin_cli::package::{encode, inspect, pack, sha256_hex};
use wordperch_plugin_cli::release::Descriptor;
use wordperch_plugin_cli::report_text;
use wordperch_plugin_cli::repository;
use wordperch_plugin_cli::scaffold::{self, Order, Place};
use wordperch_plugin_cli::trial::{self, Installed};

const USAGE: &str = "usage: wordperch-plugin new <kind> <name> [--label <name owners see>] [--into <folder>] [--sdk <folder or git address>]
       wordperch-plugin test [--offline] [<plugin folder>]
       wordperch-plugin pack [--fixture] [--unchecked] <module.wasm> <plugin.json> <package.wasm>
       wordperch-plugin check [--fixture] <plugin.json, plugin folder or package.wasm>...
       wordperch-plugin repo init <name>
       wordperch-plugin repo validate
       wordperch-plugin release prepare <inputs.json> <package.wasm> <release.json>
       wordperch-plugin release check <release.json> <package.wasm>
       wordperch-plugin shelf snapshot <folder> <source commit> <sdk sha256> <snapshot>
       wordperch-plugin shelf restore <snapshot> <lock sha256> <new folder>
       wordperch-plugin catalog <registry name> <catalog.json> [--publisher <fallback>] <repository>@sha256:<digest>=<package.wasm>...";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let command = if args.is_empty() { String::new() } else { args.remove(0) };
    let outcome = match command.as_str() {
        "new" => run_new(&mut args),
        "test" => {
            let offline = flag(&mut args, "--offline");
            match args.as_slice() {
                [] => Ok(run_test(Path::new("."), offline)),
                [folder] if !folder.starts_with('-') => Ok(run_test(Path::new(folder), offline)),
                _ => Err(Usage),
            }
        }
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
        "repo" => run_repository(&args),
        "shelf" => run_shelf(&args),
        "release" => match args.as_slice() {
            [action, config, package, out] if action == "prepare" => Ok(run_release(config, package, Some(out))),
            [action, config, package] if action == "check" => Ok(run_release(config, package, None)),
            _ => Err(Usage),
        },
        "catalog" => match (value(&mut args, "--publisher"), args.as_slice()) {
            (Ok(publisher), [name, out, packages @ ..]) if !packages.is_empty() => {
                Ok(run_catalog(name, out, packages, publisher.as_deref()))
            }
            _ => Err(Usage),
        },
        _ => Err(Usage),
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(Usage) => {
            complain(format_args!("{USAGE}{}", kinds_text()));
            ExitCode::from(2)
        }
    }
}

struct Usage;

fn flag(args: &mut Vec<String>, name: &str) -> bool {
    let found = args.iter().position(|a| a == name);
    found.map(|at| args.remove(at)).is_some()
}

fn value(args: &mut Vec<String>, name: &str) -> Result<Option<String>, Usage> {
    let Some(at) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(Usage);
    }
    args.remove(at);
    Ok(Some(args.remove(at)))
}

fn kinds_text() -> String {
    let kinds = scaffold::kinds().unwrap_or_default().into_iter();
    let lines = kinds.map(|kind| format!("\n  {:<14} {}", kind.name, kind.about));
    format!("\n\nThe kinds of plugin:{}", lines.collect::<String>())
}

fn run_new(args: &mut Vec<String>) -> Result<bool, Usage> {
    let label = value(args, "--label")?;
    let into = value(args, "--into")?;
    let sdk = value(args, "--sdk")?;
    let root = value(args, "--workspace")?;
    let register = !flag(args, "--no-register");
    let [kind, name] = args.as_slice() else {
        return Err(Usage);
    };
    let place = match root {
        Some(root) if sdk.is_none() => Place::Workspace {
            root: root.into(),
            into: into.unwrap_or_else(|| "plugins".to_owned()).into(),
            register,
        },
        None if register && into.is_none() && sdk.is_none() && Path::new(repository::FILE).is_file() => {
            if let Err(error) = repository::check_pin(Path::new(".")) {
                complain(format_args!("{error}"));
                return Ok(false);
            }
            Place::Alone {
                into: "plugins".into(),
                sdk: None,
            }
        }
        None if register => Place::Alone {
            into: into.unwrap_or_default().into(),
            sdk,
        },
        Some(_) | None => return Err(Usage),
    };
    let order = Order {
        kind: kind.clone(),
        name: name.clone(),
        label,
        place,
    };
    Ok(match scaffold::make(&order) {
        Ok(made) => {
            say(format_args!(
                "Made the {kind} plugin '{name}' in {}.",
                made.folder.display()
            ));
            say(format_args!("Next: {}.", made.next));
            true
        }
        Err(problem) => {
            complain(format_args!("wordperch-plugin new: {problem}"));
            false
        }
    })
}

fn run_test(folder: &Path, offline: bool) -> bool {
    let tried = trial::run(folder, &Installed { offline }, &mut |line| say(format_args!("{line}")));
    match tried {
        Ok(ready) => {
            for advice in &ready.advice {
                say(format_args!("advice: {advice}"));
            }
            say(format_args!(
                "The plugin is ready to install: {}",
                ready.package.display()
            ));
            true
        }
        Err(problems) => {
            complain(format_args!("{}", trial::explained(&problems)));
            false
        }
    }
}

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

fn run_catalog(name: &str, out: &str, packages: &[String], publisher: Option<&str>) -> bool {
    let mut entries = Vec::new();
    for text in packages {
        let read = Listed::read(text).and_then(|listed| Ok((read(&listed.file)?, listed)));
        let Some((package, listed)) = or_refuse(text, read.map_err(|e| vec![e])) else {
            return false;
        };
        let Some(entry) = or_refuse(&listed.file, listed.entry_with_publisher(&package, publisher)) else {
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

fn release(config: &str, package: &str, output: Option<&str>) -> Result<(), String> {
    let bytes = read(package)?;
    let found = inspect(&bytes, false);
    let Some(manifest) = found.manifest.filter(|_| found.report.ok()) else {
        return Err(report_text(package, &found.report));
    };
    let data = read(config)?;
    let problem = |error: serde_json::Error| error.to_string();
    if let Some(path) = output {
        let inputs = serde_json::from_slice(&data).map_err(problem)?;
        let descriptor = Descriptor::prepare(inputs, &manifest, &bytes)?;
        let json = serde_json::to_vec_pretty(&descriptor).map_err(problem)?;
        let mut file = fs::File::create_new(path).map_err(|error| error.to_string())?;
        file.write_all(&json).map_err(|error| error.to_string())?;
        say(format_args!("release {path}: sha256 {}", sha256_hex(&json)));
    } else {
        let descriptor: Descriptor = serde_json::from_slice(&data).map_err(problem)?;
        descriptor.check(&manifest, &bytes)?;
        say(format_args!("component matches {config}"));
    }
    Ok(())
}

fn run_release(config: &str, package: &str, output: Option<&str>) -> bool {
    match release(config, package, output) {
        Ok(()) => true,
        Err(reason) => {
            complain(format_args!("{config}: {reason}"));
            false
        }
    }
}

fn run_repository(args: &[String]) -> Result<bool, Usage> {
    let here = Path::new(".");
    let result = match args {
        [action, name] if action == "init" => repository::init(here, name).map(|()| format!("Created {name}")),
        [action] if action == "validate" => {
            repository::validate(here).map(|plugins| format!("Checked {} plugin manifests.", plugins.len()))
        }
        _ => return Err(Usage),
    };
    Ok(match result {
        Ok(message) => {
            say(format_args!("{message}"));
            true
        }
        Err(message) => {
            complain(format_args!("{message}"));
            false
        }
    })
}

fn run_shelf(args: &[String]) -> Result<bool, Usage> {
    use wordperch_plugin_cli::shelf;
    let result = match args {
        [action, input, revision, sdk, out] if action == "snapshot" => {
            shelf::snapshot(Path::new(input), revision, sdk, Path::new(out)).map(|pin| say(format_args!("{pin}")))
        }
        [action, input, pin, out] if action == "restore" => shelf::restore(Path::new(input), pin, Path::new(out)),
        _ => return Err(Usage),
    };
    if let Err(error) = result {
        complain(format_args!("shelf: {error}"));
        return Ok(false);
    }
    Ok(true)
}
