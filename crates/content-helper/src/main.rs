mod audio;
mod audiobook;
mod book_cover;
mod comic;
mod cover;
mod film;
mod pdf;
mod picture;

use std::io::{Read, Write};
use std::panic::AssertUnwindSafe;
use std::process::ExitCode;

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use wordperch_content::helper::{Job, JobResult, MAX_REQUEST_BYTES, PROTOCOL, Reply, Request};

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
        Job::PdfOutline { path } => pdf::marks(&path),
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
        Job::AudioTags { files } => audio::tags(&files),
        Job::AudioCover { from, size, output } => audio::cover(&from, size, &output),
        Job::FilmRead { files } => film::read(&files),
        Job::FilmSubtitles { file } => film::subtitles(&file),
        Job::FilmWords { files } => film::words(&files),
        Job::Audiobook { files } => audiobook::recordings(&files),
        Job::CoverCheck { path } => cover::checked(&path),
        Job::Portrait { from, small, large } => picture::portrait(&from, &small, &large),
        Job::CoverSizes { from, small, medium } => picture::cover_sizes(&from, &small, &medium),
        Job::PictureFit { from, width, output } => picture::fit(&from, width, &output),
        Job::BookCover { file, library, output } => book_cover::whole(&file, &library, &output),
    }
}

fn serve() -> Result<Reply, String> {
    apply(&limits(std::env::args().skip(1))?)?;
    let mut input = Vec::new();
    std::io::stdin()
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut input)
        .map_err(|e| format!("could not read the request: {e}"))?;
    if u64::try_from(input.len()).unwrap_or(u64::MAX) > MAX_REQUEST_BYTES {
        return Err("the request is too large".into());
    }
    let request: Request = serde_json::from_slice(&input).map_err(|e| format!("not a request: {e}"))?;
    if request.protocol != PROTOCOL {
        return Err(format!("protocol {} is not {PROTOCOL}", request.protocol));
    }
    let code = match &request.job {
        Job::ComicRead { .. } | Job::ComicRender { .. } => "invalid_comic",
        Job::AudioTags { .. } | Job::AudioCover { .. } | Job::Audiobook { .. } => "invalid_audio",
        Job::FilmRead { .. } | Job::FilmSubtitles { .. } | Job::FilmWords { .. } => "invalid_film",
        Job::CoverCheck { .. } => "invalid_cover",
        Job::Portrait { .. } | Job::CoverSizes { .. } | Job::PictureFit { .. } | Job::BookCover { .. } => {
            "invalid_picture"
        }
        Job::Echo { .. }
        | Job::Limits
        | Job::Pdfium
        | Job::PdfRead { .. }
        | Job::PdfOutline { .. }
        | Job::PdfWords { .. }
        | Job::PdfRender { .. } => "invalid_pdf",
    };
    Ok(std::panic::catch_unwind(AssertUnwindSafe(|| run(request.job)))
        .unwrap_or_else(|_| Reply::Failed { code: code.into() }))
}

fn report(message: std::fmt::Arguments<'_>) {
    drop(writeln!(
        std::io::stderr().lock(),
        "wordperch-content-helper: {message}"
    ));
}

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
                    report(format_args!("could not write the reply: {e}"));
                    ExitCode::from(1)
                }
            }
        }
        Err(reason) => {
            report(format_args!("{reason}"));
            ExitCode::from(2)
        }
    }
}
