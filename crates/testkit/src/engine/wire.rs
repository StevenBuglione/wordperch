use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::transcript::multiplex;
use super::{Input, Request, State, Transcript, lock, routes};

pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) body: Option<Value>,
    pub(super) attach: Option<Attach>,
    pub(super) hold: Option<String>,
    pub(super) raw: Option<Vec<u8>>,
}

impl Reply {
    pub(super) fn with_raw(mut self, bytes: Vec<u8>) -> Self {
        self.raw = Some(bytes);
        self
    }
}

pub(super) struct Attach {
    pub(super) container: String,
    pub(super) transcript: Transcript,
    pub(super) image: String,
    pub(super) command: Vec<String>,
}

pub(super) fn reply(status: u16, body: Value) -> Reply {
    Reply {
        status,
        body: Some(body),
        attach: None,
        hold: None,
        raw: None,
    }
}

pub(super) fn empty(status: u16) -> Reply {
    Reply {
        status,
        body: None,
        attach: None,
        hold: None,
        raw: None,
    }
}

pub(super) fn serve(engine: &str, stream: UnixStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    while let Some(request) = read_request(&mut reader)? {
        let answer = routes::route(engine, &request, state);
        let created = request.line() == "POST /containers/create";
        let (delay, waits) = {
            let mut state = lock(state);
            state.requests.push(request);
            let waits = created && std::mem::take(&mut state.holds_next);
            state.holding |= waits;
            (state.creating.filter(|_| created), waits)
        };
        if let Some(delay) = delay {
            pause(delay);
        }
        while waits && lock(state).holding {
            pause(Duration::from_millis(5));
        }
        if let Some(attach) = answer.attach {
            return attached(&attach, answer.hold.is_some(), &mut reader, &mut writer, state);
        }
        let body = answer
            .raw
            .unwrap_or_else(|| answer.body.map_or_else(Vec::new, |b| b.to_string().into_bytes()));
        let head = format!(
            "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nApi-Version: 1.41\r\n\r\n",
            answer.status,
            body.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(&body)?;
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "each fake engine connection is served on a thread of its own"
)]
fn pause(time: Duration) {
    std::thread::sleep(time);
}

fn attached(
    attach: &Attach,
    held: bool,
    reader: &mut BufReader<UnixStream>,
    writer: &mut UnixStream,
    state: &Mutex<State>,
) -> std::io::Result<()> {
    writer.write_all(
        b"HTTP/1.1 101 UPGRADED\r\nContent-Type: application/vnd.docker.multiplexed-stream\r\n\
          Connection: Upgrade\r\nUpgrade: tcp\r\n\r\n",
    )?;
    play(attach, reader, writer, state)?;
    let until = attach.transcript.ends_after.map(|after| Instant::now() + after);
    if held || until.is_some() {
        wait_while_running(attach, until, state);
    }
    let stopping = {
        let state = lock(state);
        state.stopped.contains(&attach.container) && !state.killed.contains(&attach.container)
    };
    if let (true, Some(frames)) = (stopping, &attach.transcript.stops) {
        writer.write_all(&multiplex(frames))?;
        writer.flush()?;
    }
    writer.shutdown(std::net::Shutdown::Both)
}

fn wait_while_running(attach: &Attach, until: Option<Instant>, state: &Mutex<State>) {
    let running = || {
        let state = lock(state);
        state.containers.contains_key(&attach.container)
            && !state.killed.contains(&attach.container)
            && !state.stopped.contains(&attach.container)
    };
    while running() && until.is_none_or(|until| Instant::now() < until) {
        pause(Duration::from_millis(10));
    }
}

fn play(
    attach: &Attach,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    state: &Mutex<State>,
) -> std::io::Result<()> {
    let transcript = &attach.transcript;
    let mut at = 0;
    for &read in &transcript.reads {
        let read = read.min(transcript.frames.len());
        writer.write_all(&transcript.multiplexed_range(at, read))?;
        writer.flush()?;
        at = read;
        let mut line = Vec::new();
        reader.read_until(b'\n', &mut line)?;
        let (gone, program) = {
            let mut state = lock(state);
            state.inputs.push(Input {
                image: attach.image.clone(),
                command: attach.command.clone(),
                bytes: line.clone(),
            });
            let program = state.programs.of(&attach.image);
            let spec = state.containers.get(&attach.container).cloned();
            let gone = spec.is_none() || state.killed.contains(&attach.container);
            (gone, program.zip(spec))
        };
        if gone {
            return Ok(());
        }
        if let Some((program, spec)) = program {
            let reaction = program.read(&spec, &line);
            if let (Some(exit), Some(assigned)) = (reaction.exit, lock(state).assigned.get_mut(&attach.container)) {
                assigned.exit = exit;
            }
            writer.write_all(&multiplex(&reaction.frames))?;
            writer.flush()?;
            if reaction.dies {
                return Err(std::io::ErrorKind::ConnectionAborted.into());
            }
        }
    }
    writer.write_all(&transcript.multiplexed_range(at, transcript.frames.len()))
}

fn read_request(reader: &mut impl BufRead) -> std::io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("").to_owned();
    let (mut length, mut chunked) = (0usize, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((&header, ""));
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
            _ => {}
        }
    }
    let body = if chunked {
        read_chunked(reader)?
    } else {
        read_exact(reader, length)?
    };
    Ok(Some(Request {
        method,
        target: unversioned(&target),
        body,
    }))
}

fn read_exact(reader: &mut impl BufRead, length: usize) -> std::io::Result<Vec<u8>> {
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(body)
}

fn read_chunked(reader: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
        let mut chunk = read_exact(reader, size + 2)?;
        chunk.truncate(size);
        body.extend_from_slice(&chunk);
        if size == 0 {
            return Ok(body);
        }
    }
}

fn unversioned(target: &str) -> String {
    let rest = target.strip_prefix("/v").and_then(|r| r.split_once('/'));
    match rest {
        Some((version, path))
            if version.chars().all(|c| c.is_ascii_digit() || c == '.') && !path.starts_with("libpod") =>
        {
            format!("/{path}")
        }
        _ => target.to_owned(),
    }
}
