//! Native code out of the server's process: the protocol and launcher of `wordperch-content-helper`.
//!
//! pdfium (PDF text and pages) and unRAR (CBR comics) are C and C++ libraries that read whatever a library holds. A
//! crafted file that crashes or hijacks one must not take the server, its keys or its database with it. So the server
//! never links them: for each such job it starts the helper program, which does that one job and exits.
//!
//! - **One job per process.** The server writes one [`Request`] as JSON on the helper's standard input and closes
//!   it; the helper writes one [`Reply`] as JSON on its standard output and exits 0. Anything else (no reply, a
//!   reply that isn't JSON, a signal) is a [`HelperError`], never a partial result.
//! - **Limits.** Before it reads the request, the helper caps its own address space, CPU time, size of any file it
//!   writes and core dumps ([`Limits::arguments`]); the launcher kills it at a wall-clock timeout and stops reading
//!   once its output passes [`Limits::output_bytes`]. Its environment is empty except for what [`Helper::env`] adds.
//! - **Versioned.** [`PROTOCOL`] is sent with every request and a helper refuses any other, so a server and a helper
//!   from different builds fail cleanly instead of misreading each other.
//!
//! The format slices add their jobs to [`Job`] and [`JobResult`]: PDF text, words and pages ([`crate::pdf`]); a RAR's
//! entries and an entry's bytes. The server calls [`Helper::run`] from a blocking thread (`spawn_blocking`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// The protocol version both sides must agree on.
pub const PROTOCOL: u32 = 1;

/// The helper program's file name, installed next to the server's executable.
pub const PROGRAM: &str = "wordperch-content-helper";

/// The environment variable that names the helper program instead (development and tests).
pub const PROGRAM_ENV: &str = "WORDPERCH_CONTENT_HELPER";

/// The environment variable that names the pdfium library (`libpdfium.so`). The helper falls back on the one its
/// build named (Nix's pdfium); [`Helper::locate`] passes the server's own setting on.
pub const PDFIUM_ENV: &str = "WORDPERCH_PDFIUM_LIBRARY";

/// The most a request may be: requests carry paths and numbers, never a book's bytes.
pub const MAX_REQUEST_BYTES: u64 = 1 << 20;

/// One job for the helper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub protocol: u32,
    pub job: Job,
}

/// What the helper is asked to do. Paths are absolute and name files the server already checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Job {
    /// Returns its text: proves the helper starts, reads, answers and exits, with no native code involved.
    Echo { text: String },
    /// Reports the limits it runs under, so the server (at start) and the tests can check they took.
    Limits,
    /// Loads pdfium and reports it: the server runs this at start, so a missing library fails there.
    Pdfium,
    /// A PDF's pages, outline and metadata, and the text of every page ([`crate::pdf::PdfSource`]).
    PdfRead { path: PathBuf },
    /// The text and the word boxes of every page of the chapter page `page` (from 0) is in; the other pages only
    /// their sizes.
    PdfWords { path: PathBuf, page: u32 },
    /// Page `page` (from 0) drawn `width` pixels wide into `output`, PNG when `text`, else JPEG.
    PdfRender {
        path: PathBuf,
        page: u32,
        width: u32,
        text: bool,
        output: PathBuf,
    },
    /// A RAR comic's pages and ComicInfo.xml ([`crate::comic::ComicBook`]), each page written to `extract` too.
    ComicRead { path: PathBuf, extract: Option<PathBuf> },
    /// Page `page` (from 0) of a comic drawn at most `width` pixels wide into `output` as a JPEG; a 7z or RAR page
    /// is read from `extracted` when it was kept there.
    ComicRender {
        path: PathBuf,
        page: u32,
        width: u32,
        extracted: Option<PathBuf>,
        output: PathBuf,
    },
}

/// What a job produced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum JobResult {
    Echo {
        text: String,
    },
    /// Each limit's soft value; `None` where it is unlimited.
    Limits {
        memory_bytes: Option<u64>,
        cpu_seconds: Option<u64>,
        file_bytes: Option<u64>,
        core_bytes: Option<u64>,
    },
    /// The pdfium library the helper loaded.
    Pdfium {
        library: String,
    },
    Pdf(crate::pdf::PdfSource),
    PdfPage(crate::pdf::DrawnPage),
    Comic(crate::comic::ComicBook),
    ComicPage(crate::pdf::DrawnPage),
}

/// The helper's one answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum Reply {
    Done {
        result: JobResult,
    },
    /// The job could not be done for a reason the server reports as it is, such as `invalid_pdf`.
    Failed {
        code: String,
    },
}

/// Resource limits for one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Killed after this long, whatever it is doing.
    pub timeout: Duration,
    /// Address space (`RLIMIT_AS`).
    pub memory_bytes: u64,
    /// CPU time (`RLIMIT_CPU`), in seconds.
    pub cpu_seconds: u64,
    /// The largest file it may write (`RLIMIT_FSIZE`): a page it draws, an entry it extracts.
    pub file_bytes: u64,
    /// The most of its standard output that is read; more is a failure.
    pub output_bytes: usize,
}

impl Default for Limits {
    /// Enough for a 5000-page PDF's text or a 2160-pixel page; far below what a runaway job would take.
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(120),
            memory_bytes: 2 << 30,
            cpu_seconds: 120,
            file_bytes: 1 << 30,
            output_bytes: 64 << 20,
        }
    }
}

impl Limits {
    /// The command line that tells the helper its limits, which it applies before reading anything.
    pub fn arguments(&self) -> Vec<String> {
        vec![
            format!("--memory-bytes={}", self.memory_bytes),
            format!("--cpu-seconds={}", self.cpu_seconds),
            format!("--file-bytes={}", self.file_bytes),
        ]
    }
}

/// Why a run gave no reply.
#[derive(Debug, thiserror::Error)]
pub enum HelperError {
    #[error("the content helper could not start: {0}")]
    Start(std::io::Error),
    #[error("the content helper took longer than {0:?}")]
    TimedOut(Duration),
    #[error("the content helper wrote more than {0} bytes")]
    OutputTooLarge(usize),
    #[error("the content helper stopped without an answer ({status}): {stderr}")]
    Crashed { status: String, stderr: String },
    #[error("the content helper's answer is not a reply: {0}")]
    Unreadable(serde_json::Error),
    #[error("the content helper failed: {0}")]
    Io(#[from] std::io::Error),
}

/// How to start the helper.
#[derive(Debug, Clone)]
pub struct Helper {
    program: PathBuf,
    limits: Limits,
    env: Vec<(String, String)>,
}

impl Helper {
    pub fn new(program: impl Into<PathBuf>, limits: Limits) -> Self {
        Self {
            program: program.into(),
            limits,
            env: Vec::new(),
        }
    }

    /// The installed helper: [`PROGRAM_ENV`] when set, else [`PROGRAM`] next to the running executable; with the
    /// server's [`PDFIUM_ENV`], when set.
    pub fn locate(limits: Limits) -> std::io::Result<Self> {
        let program = match std::env::var_os(PROGRAM_ENV) {
            Some(path) => PathBuf::from(path),
            None => std::env::current_exe()?.with_file_name(PROGRAM),
        };
        let helper = Self::new(program, limits);
        Ok(match std::env::var(PDFIUM_ENV) {
            Ok(library) => helper.env(PDFIUM_ENV, &library),
            Err(_) => helper,
        })
    }

    /// Adds a variable to the helper's otherwise empty environment (pdfium's library path, for one).
    #[must_use]
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Runs one job to its reply.
    pub fn run(&self, job: Job) -> Result<Reply, HelperError> {
        let request = serde_json::to_vec(&Request {
            protocol: PROTOCOL,
            job,
        })
        .map_err(HelperError::Unreadable)?;
        let output = self.exchange(&request)?;
        serde_json::from_slice(&output).map_err(HelperError::Unreadable)
    }

    /// Starts the program, sends `input`, and returns its standard output once it has exited 0.
    pub fn exchange(&self, input: &[u8]) -> Result<Vec<u8>, HelperError> {
        let mut child = Command::new(&self.program)
            .args(self.limits.arguments())
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(HelperError::Start)?;
        let result = self.supervise(&mut child, input);
        if result.is_err() {
            // Already gone or killed here; either way it is reaped so no zombie is left.
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }

    fn supervise(&self, child: &mut Child, input: &[u8]) -> Result<Vec<u8>, HelperError> {
        let mut stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("no stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| std::io::Error::other("no stderr"))?;
        let input = input.to_vec();
        // A helper that doesn't read its input must not block the server: write from a thread of its own.
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
        let limit = self.limits.output_bytes;
        let overflow = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&overflow);
        let out = std::thread::spawn(move || read_capped(stdout, limit, Some(flag.as_ref())));
        let err = std::thread::spawn(move || read_capped(stderr, 16 << 10, None));
        let status = self.wait(child, &overflow);
        let _ = writer.join();
        if overflow.load(Ordering::Relaxed) {
            return Err(HelperError::OutputTooLarge(limit));
        }
        let status = status?;
        let output = out
            .join()
            .map_err(|_| std::io::Error::other("stdout reader panicked"))??;
        let diagnostics = err
            .join()
            .map_err(|_| std::io::Error::other("stderr reader panicked"))??;
        if !status.success() {
            return Err(HelperError::Crashed {
                status: status.to_string(),
                stderr: String::from_utf8_lossy(&diagnostics)
                    .trim()
                    .chars()
                    .take(2000)
                    .collect(),
            });
        }
        Ok(output)
    }

    /// Waits for the child to exit, killing it at the timeout. Polls: a job takes milliseconds to minutes, so a
    /// few milliseconds of lag at the end costs nothing and needs no signal handling.
    fn wait(&self, child: &mut Child, overflow: &AtomicBool) -> Result<ExitStatus, HelperError> {
        let deadline = Instant::now() + self.limits.timeout;
        let mut pause = Duration::from_millis(1);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if overflow.load(Ordering::Relaxed) {
                let _ = child.kill();
                return Ok(child.wait()?);
            }
            let now = Instant::now();
            if now >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HelperError::TimedOut(self.limits.timeout));
            }
            std::thread::sleep(pause.min(deadline - now));
            pause = (pause * 2).min(Duration::from_millis(50));
        }
    }
}

/// Reads `source` to its end, keeping at most `limit` bytes. Past that it raises `overflow`, when given, and stops
/// (closing the pipe, so a writer that goes on gets `EPIPE`); without one it drains the rest, so diagnostics never
/// block the helper.
fn read_capped(mut source: impl Read, limit: usize, overflow: Option<&AtomicBool>) -> std::io::Result<Vec<u8>> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 1 << 14];
    loop {
        let n = source.read(&mut buf)?;
        if n == 0 {
            return Ok(kept);
        }
        let room = limit.saturating_sub(kept.len());
        if n > room
            && let Some(flag) = overflow
        {
            flag.store(true, Ordering::Relaxed);
            return Ok(kept);
        }
        kept.extend_from_slice(&buf[..n.min(room)]);
    }
}
