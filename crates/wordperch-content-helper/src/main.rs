//! `wordperch-content-helper`: one native book-format job per process (see `wordperch_content::helper`).
//!
//! It caps its own resources from its arguments, then reads one request from standard input, writes one reply to
//! standard output and exits 0. A request it can't read, or from another protocol version, exits 2 with the reason
//! on standard error. The PDF jobs run pdfium ([`pdf`]), the comic jobs `UnRAR` and the picture decoders ([`comic`]);
//! a job that panics is answered as an unreadable file.

mod comic;
mod pdf;

use std::io::{Read, Write};
use std::panic::AssertUnwindSafe;
use std::process::ExitCode;

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use wordperch_content::helper::{Job, JobResult, MAX_REQUEST_BYTES, PROTOCOL, Reply, Request};

/// The limits named on the command line, as `--memory-bytes=N`, `--cpu-seconds=N` and `--file-bytes=N`.
fn limits(args: impl Iterator<Item = String>) -> Result<Vec<(Resource, u64)>, String> {
    let mut out = vec![(Resource::Core, 0)];
    for arg in args {
        let (name, value) = arg.split_once('=').ok_or_else(|| format!("unknown argument {arg}"))?;
        let value: u64 = value.parse().map_err(|_| format!("{name} needs a number"))?;
        let resource = match name {
            "--memory-bytes" => Resource::As,
            "--cpu-seconds" => Resource::Cpu,
            "--file-bytes" => Resource::Fsize,
            _ => return Err(format!("unknown argument {name}")),
        };
        out.push((resource, value));
    }
    Ok(out)
}

/// Caps this process: soft and hard limits alike, so the job can't raise them again.
fn apply(limits: &[(Resource, u64)]) -> Result<(), String> {
    for &(resource, value) in limits {
        let limit = Rlimit {
            current: Some(value),
            maximum: Some(value),
        };
        setrlimit(resource, limit).map_err(|e| format!("could not limit {resource:?}: {e}"))?;
    }
    Ok(())
}

fn run(job: Job) -> Reply {
    match job {
        Job::Echo { text } => Reply::Done {
            result: JobResult::Echo { text },
        },
        Job::Limits => Reply::Done {
            result: JobResult::Limits {
                memory_bytes: getrlimit(Resource::As).current,
                cpu_seconds: getrlimit(Resource::Cpu).current,
                file_bytes: getrlimit(Resource::Fsize).current,
                core_bytes: getrlimit(Resource::Core).current,
            },
        },
        Job::Pdfium => pdf::probe(),
        Job::PdfRead { path } => pdf::read(&path),
        Job::PdfWords { path, page } => pdf::words(&path, page),
        Job::PdfRender {
            path,
            page,
            width,
            text,
            output,
        } => pdf::render(&path, page, width, text, &output),
        Job::ComicRead { path, extract } => comic::read(&path, extract.as_deref()),
        Job::ComicRender {
            path,
            page,
            width,
            extracted,
            output,
        } => comic::render(&path, page, width, extracted.as_deref(), &output),
    }
}

fn serve() -> Result<Reply, String> {
    apply(&limits(std::env::args().skip(1))?)?;
    let mut input = Vec::new();
    std::io::stdin()
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut input)
        .map_err(|e| format!("could not read the request: {e}"))?;
    if input.len() as u64 > MAX_REQUEST_BYTES {
        return Err("the request is too large".into());
    }
    let request: Request = serde_json::from_slice(&input).map_err(|e| format!("not a request: {e}"))?;
    if request.protocol != PROTOCOL {
        return Err(format!("protocol {} is not {PROTOCOL}", request.protocol));
    }
    // pdfium-render asserts on some answers from pdfium; a broken file must not read as a broken helper.
    let code = if matches!(request.job, Job::ComicRead { .. } | Job::ComicRender { .. }) {
        "invalid_comic"
    } else {
        "invalid_pdf"
    };
    Ok(std::panic::catch_unwind(AssertUnwindSafe(|| run(request.job)))
        .unwrap_or_else(|_| Reply::Failed { code: code.into() }))
}

#[allow(clippy::print_stderr)]
fn main() -> ExitCode {
    match serve() {
        Ok(reply) => {
            let mut out = std::io::stdout().lock();
            match serde_json::to_writer(&mut out, &reply)
                .map_err(std::io::Error::from)
                .and_then(|()| out.flush())
            {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("wordperch-content-helper: could not write the reply: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Err(reason) => {
            eprintln!("wordperch-content-helper: {reason}");
            ExitCode::from(2)
        }
    }
}
