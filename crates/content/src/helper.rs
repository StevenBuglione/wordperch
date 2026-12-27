use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 1;

pub const PROGRAM: &str = "wordperch-content-helper";

pub const PROGRAM_ENV: &str = "WORDPERCH_CONTENT_HELPER";

pub const PDFIUM_ENV: &str = "WORDPERCH_PDFIUM_LIBRARY";

pub const MAX_REQUEST_BYTES: u64 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub protocol: u32,
    pub job: Job,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Job {
    Echo {
        text: String,
    },
    Limits,
    Pdfium,
    PdfRead {
        path: PathBuf,
    },
    PdfOutline {
        path: PathBuf,
    },
    PdfWords {
        path: PathBuf,
        page: u32,
    },
    PdfRender {
        path: PathBuf,
        page: u32,
        width: u32,
        text: bool,
        output: PathBuf,
    },
    ComicRead {
        path: PathBuf,
        extract: Option<PathBuf>,
    },
    ComicRender {
        path: PathBuf,
        page: u32,
        width: u32,
        extracted: Option<PathBuf>,
        output: PathBuf,
    },
    AudioTags {
        files: Vec<PathBuf>,
    },
    AudioCover {
        from: crate::audio::CoverIn,
        size: u32,
        output: PathBuf,
    },
    FilmRead {
        files: Vec<PathBuf>,
    },
    FilmSubtitles {
        file: PathBuf,
    },
    FilmWords {
        files: Vec<crate::film::Words>,
    },
    Audiobook {
        files: Vec<PathBuf>,
    },
    CoverCheck {
        path: PathBuf,
    },
    Portrait {
        from: PathBuf,
        small: PathBuf,
        large: PathBuf,
    },
    CoverSizes {
        from: PathBuf,
        small: PathBuf,
        medium: PathBuf,
    },
    PictureFit {
        from: PathBuf,
        width: u32,
        output: PathBuf,
    },
    BookCover {
        file: PathBuf,
        library: PathBuf,
        output: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum JobResult {
    Echo {
        text: String,
    },
    Limits {
        memory_bytes: Option<u64>,
        cpu_seconds: Option<u64>,
        file_bytes: Option<u64>,
        core_bytes: Option<u64>,
    },
    Pdfium {
        library: String,
    },
    Pdf(crate::pdf::PdfSource),
    PdfOutline {
        marks: Vec<crate::contents::PageMark>,
    },
    PdfPage(crate::pdf::DrawnPage),
    Comic(crate::comic::ComicBook),
    ComicPage(crate::pdf::DrawnPage),
    Audio(crate::audio::Answer),
    Films {
        films: Vec<Option<crate::film::Film>>,
    },
    FilmSubtitles {
        tracks: Vec<crate::film::Subtitles>,
    },
    FilmWords {
        files: Vec<Vec<crate::film::Line>>,
    },
    Audiobook {
        recordings: Vec<Option<crate::audiobook::Recording>>,
    },
    Cover(crate::cover::Checked),
    Portrait {
        width: u32,
        height: u32,
    },
    BookCover {
        whole: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum Reply {
    Done { result: JobResult },
    Failed { code: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub timeout: Duration,
    pub memory_bytes: u64,
    pub cpu_seconds: u64,
    pub file_bytes: u64,
    pub output_bytes: usize,
}

impl Default for Limits {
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
    pub fn arguments(&self) -> Vec<String> {
        vec![
            format!("--memory-bytes={}", self.memory_bytes),
            format!("--cpu-seconds={}", self.cpu_seconds),
            format!("--file-bytes={}", self.file_bytes),
        ]
    }
}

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

    #[must_use]
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn run(&self, job: Job) -> Result<Reply, HelperError> {
        let request = serde_json::to_vec(&Request {
            protocol: PROTOCOL,
            job,
        })
        .map_err(HelperError::Unreadable)?;
        let output = self.exchange(&request)?;
        serde_json::from_slice(&output).map_err(HelperError::Unreadable)
    }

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
            drop(child.kill());
            drop(child.wait());
        }
        result
    }

    fn supervise(&self, child: &mut Child, input: &[u8]) -> Result<Vec<u8>, HelperError> {
        let mut stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("no stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| std::io::Error::other("no stderr"))?;
        let input = input.to_vec();
        let writer = std::thread::spawn(move || {
            drop(stdin.write_all(&input));
        });
        let limit = self.limits.output_bytes;
        let overflow = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&overflow);
        let out = std::thread::spawn(move || read_capped(stdout, limit, Some(flag.as_ref())));
        let err = std::thread::spawn(move || read_capped(stderr, 16 << 10, None));
        let status = self.wait(child, &overflow);
        drop(writer.join());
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

    fn wait(&self, child: &mut Child, overflow: &AtomicBool) -> Result<ExitStatus, HelperError> {
        let deadline = Instant::now() + self.limits.timeout;
        let mut pause = Duration::from_millis(1);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if overflow.load(Ordering::Relaxed) {
                drop(child.kill());
                return Ok(child.wait()?);
            }
            let now = Instant::now();
            if now >= deadline {
                drop(child.kill());
                drop(child.wait());
                return Err(HelperError::TimedOut(self.limits.timeout));
            }
            #[expect(
                clippy::disallowed_methods,
                reason = "the helper is waited for on a blocking thread, never on a runtime worker"
            )]
            std::thread::sleep(pause.min(deadline - now));
            pause = (pause * 2).min(Duration::from_millis(50));
        }
    }
}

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
        kept.extend_from_slice(buf.get(..n.min(room)).unwrap_or_default());
    }
}
