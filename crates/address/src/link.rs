use std::io;
use std::os::fd::AsRawFd as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use wordperch_address_api::PROGRAM_SOCKET;
use wordperch_address_api::program::{LARGEST_STATE, LONGEST_LINE, PROTOCOL, Said, Told};

use crate::Inner;

const ANSWERS_FIRST: Duration = Duration::from_millis(300);

pub(crate) fn listen(files: &crate::files::Files, name: &str) -> io::Result<UnixListener> {
    files.make_folder()?;
    let path = files.path(name);
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let folder = std::fs::File::open(files.path(""))?;
    UnixListener::bind(format!("/proc/self/fd/{}/{name}", folder.as_raw_fd()))
}

pub(crate) async fn is_own_user(stream: &UnixStream) -> bool {
    let own = std::fs::metadata("/proc/self").map(|found| std::os::unix::fs::MetadataExt::uid(&found));
    matches!((stream.peer_cred(), own), (Ok(peer), Ok(own)) if peer.uid() == own)
}

fn open_link(inner: &Inner) -> Option<UnixListener> {
    let listener = listen(&inner.files, PROGRAM_SOCKET)
        .inspect_err(|error| {
            tracing::warn!(%error, "a secure address can't be made: its private socket could not be opened");
        })
        .ok()?;
    let wanted = inner.live().kept.reach.is_some() && inner.own.is_none();
    if let Err(error) = inner.files.want(wanted) {
        tracing::warn!(%error, "the program that makes the secure address could not be asked to start");
    }
    Some(listener)
}

pub(crate) async fn serve(inner: Arc<Inner>, address_changed: impl Fn() + Send + Sync) {
    let Some(listener) = open_link(&inner) else {
        return;
    };
    let mut open = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                if let Ok((stream, _)) = accepted && is_own_user(&stream).await {
                    open.spawn(talk(Arc::clone(&inner), stream));
                }
            }
            Some(_) = open.join_next() => {}
            () = inner.moved.notified() => {
                tokio::time::sleep(ANSWERS_FIRST).await;
                address_changed();
            }
        }
    }
}

struct Talk {
    from: BufReader<OwnedReadHalf>,
    to: OwnedWriteHalf,
}

impl Talk {
    async fn hear(&mut self) -> Option<Said> {
        let mut line = Vec::new();
        let limit = u64::try_from(LONGEST_LINE).unwrap_or(u64::MAX);
        (&mut self.from).take(limit).read_until(b'\n', &mut line).await.ok()?;
        if line.pop() != Some(b'\n') {
            return None;
        }
        serde_json::from_slice(&line)
            .inspect_err(|_| tracing::warn!("the program that makes the secure address said something unreadable"))
            .ok()
    }

    async fn tell(&mut self, told: &Told) -> Option<()> {
        let mut line = serde_json::to_vec(told).ok()?;
        line.push(b'\n');
        self.to.write_all(&line).await.ok()
    }
}

async fn talk(inner: Arc<Inner>, stream: UnixStream) {
    let (from, to) = stream.into_split();
    let mut talk = Talk {
        from: BufReader::new(from),
        to,
    };
    while let Some(said) = talk.hear().await {
        let answer = match said {
            Said::Hello { protocol } => {
                if protocol == PROTOCOL {
                    with_program(&inner, &mut talk).await;
                } else {
                    tracing::warn!(
                        protocol,
                        "the program that makes the secure address is from another version"
                    );
                }
                return;
            }
            Said::Status => Told::Status(inner.status()),
            Said::Turn { reach } => match inner.turn(reach) {
                Ok(()) => Told::Status(inner.status()),
                Err(refusal) => Told::Refused(refusal),
            },
            Said::Now(_) | Said::Keep { .. } => return,
        };
        if talk.tell(&answer).await.is_none() {
            return;
        }
    }
}

async fn with_program(inner: &Inner, talk: &mut Talk) {
    let mut news = inner.changed.subscribe();
    let number = {
        let mut live = inner.live();
        live.connection = live.connection.wrapping_add(1);
        live.connected = true;
        live.report = None;
        live.connection
    };
    inner.tell_program();
    let mut state = inner.files.state();
    loop {
        tokio::select! {
            told = news.changed() => {
                if told.is_err() || inner.live().connection != number {
                    return;
                }
                let (reach, name) = {
                    let live = inner.live();
                    (live.kept.reach, live.kept.name.clone())
                };
                let Some((reach, name)) = reach.zip(name).filter(|_| inner.own.is_none()) else {
                    talk.tell(&Told::Stop { forget: inner.own.is_none() }).await;
                    break;
                };
                let work = Told::Work { reach, name, state: state.clone() };
                if talk.tell(&work).await.is_none() {
                    break;
                }
            }
            said = talk.hear() => match said {
                Some(Said::Now(report)) if report.is_sound() => inner.hears(report),
                Some(Said::Now(_)) => {
                    tracing::warn!("the program that makes the secure address reported something impossible");
                }
                Some(Said::Keep { name, value }) => {
                    let Some(answer) = keep(inner, &mut state, name, value) else {
                        break;
                    };
                    if talk.tell(&answer).await.is_none() {
                        break;
                    }
                }
                Some(Said::Hello { .. } | Said::Status | Said::Turn { .. }) | None => break,
            }
        }
    }
    let mut live = inner.live();
    if live.connection == number {
        live.connected = false;
        live.quiet_since = Instant::now();
    }
}

fn keep(inner: &Inner, state: &mut crate::State, name: String, value: Option<String>) -> Option<Told> {
    inner.live().kept.reach?;
    let before = state.clone();
    match value {
        Some(value) => state.insert(name.clone(), value),
        None => state.remove(&name),
    };
    let size: usize = state.iter().map(|(name, value)| name.len() + value.len()).sum();
    if size <= LARGEST_STATE {
        match inner.files.keep_state(state) {
            Ok(()) => return Some(Told::Kept { name }),
            Err(error) => tracing::warn!(%error, "the Tailscale sign-in could not be saved"),
        }
    }
    *state = before;
    Some(Told::Refused(wordperch_address_api::Refusal::NotKept))
}
