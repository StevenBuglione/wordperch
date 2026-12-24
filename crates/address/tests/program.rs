#![expect(clippy::unwrap_used, reason = "a stand-in that cannot be set up fails the test")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use wordperch_address::Address;
use wordperch_address::visitors::Visitors;
use wordperch_address_api::program::{PROTOCOL, Report, Said, Told};
use wordperch_address_api::visitor::Visitor;
use wordperch_address_api::{
    Addresses as _, KEPT_FILE, PROGRAM_SOCKET, Phase, Place, Reach, Refusal, Trouble, VISITOR_SOCKET, WANTED_FILE,
};

const LINK: &str = "https://login.tailscale.com/a/1b2c3d";
const ORIGIN: &str = "https://shelf-k4mq.tail1234.ts.net";

struct Server {
    folder: tempfile::TempDir,
    address: Address,
    changes: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}

fn place(folder: &Path, own: Option<&str>) -> Place {
    Place {
        folder: folder.join("address"),
        key_file: folder.join("key.tink"),
        own_address: own.map(str::to_owned),
    }
}

async fn serve(folder: tempfile::TempDir, own: Option<&str>) -> Server {
    wordperch_crypto::tink::make_first_key(&folder.path().join("key.tink")).unwrap();
    let address = Address::open(Some(place(folder.path(), own)));
    let changes = Arc::new(AtomicUsize::new(0));
    let (served, counted) = (address.clone(), Arc::clone(&changes));
    let task = tokio::spawn(async move {
        served
            .serve(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            })
            .await;
    });
    let socket = folder.path().join("address").join(PROGRAM_SOCKET);
    while UnixStream::connect(&socket).await.is_err() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Server {
        folder,
        address,
        changes,
        task,
    }
}

struct Program {
    from: BufReader<OwnedReadHalf>,
    to: OwnedWriteHalf,
}

impl Program {
    async fn connect(server: &Server) -> Self {
        let socket = server.folder.path().join("address").join(PROGRAM_SOCKET);
        let (from, to) = UnixStream::connect(socket).await.unwrap().into_split();
        Self {
            from: BufReader::new(from),
            to,
        }
    }

    async fn say(&mut self, said: &Said) {
        let mut line = serde_json::to_vec(said).unwrap();
        line.push(b'\n');
        self.to.write_all(&line).await.unwrap();
    }

    async fn hear(&mut self) -> Option<Told> {
        let mut line = String::new();
        let read = tokio::time::timeout(Duration::from_secs(5), self.from.read_line(&mut line));
        (read.await.unwrap().unwrap() > 0).then(|| serde_json::from_str(&line).unwrap())
    }

    async fn starts(server: &Server) -> (Self, Option<Told>) {
        let mut program = Self::connect(server).await;
        program.say(&Said::Hello { protocol: PROTOCOL }).await;
        let told = program.hear().await;
        (program, told)
    }
}

fn report(phase: Phase) -> Report {
    Report {
        phase,
        link: phase.waits_for_person().then(|| LINK.to_owned()),
        origin: (phase == Phase::Ready).then(|| ORIGIN.to_owned()),
        trouble: None,
        signed_in_until: None,
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    let mut waited = 0;
    while !done() {
        assert!(waited < 400, "never happened: {what}");
        waited += 1;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn the_address_is_made_step_by_step_and_kept() {
    let server = serve(tempfile::tempdir().unwrap(), None).await;
    server.address.turn(Some(Reach::Private)).unwrap();
    let (mut program, told) = Program::starts(&server).await;
    let Some(Told::Work { reach, name, state }) = told else {
        panic!("no work: {told:?}");
    };
    assert_eq!((reach, state.len()), (Reach::Private, 0));
    assert!(name.starts_with("shelf-"), "{name}");
    let mut before = 0;
    for phase in [
        Phase::Starting,
        Phase::SignIn,
        Phase::Approve,
        Phase::Certificate,
        Phase::Checking,
        Phase::Ready,
    ] {
        program.say(&Said::Now(report(phase))).await;
        until("the step shows", || server.address.status().phase == phase).await;
        let status = server.address.status();
        assert!(status.percent > before, "{phase:?}");
        assert_eq!(status.link.is_some(), phase.waits_for_person());
        before = status.percent;
    }
    assert_eq!(server.address.status().origin.as_deref(), Some(ORIGIN));
    until("the server learns its new address", || {
        server.changes.load(Ordering::SeqCst) == 1
    })
    .await;
    server.task.abort();
    let again = Address::open(Some(place(server.folder.path(), None)));
    assert_eq!(again.status().origin.as_deref(), Some(ORIGIN));
}

#[tokio::test]
async fn the_sign_in_is_kept_sealed_and_given_back_only_with_the_same_key() {
    let mut server = serve(tempfile::tempdir().unwrap(), None).await;
    server.address.turn(Some(Reach::Private)).unwrap();
    let (mut program, _) = Program::starts(&server).await;
    let secret = "a very recognisable machine key";
    program
        .say(&Said::Keep {
            name: "_machinekey".to_owned(),
            value: Some(secret.to_owned()),
        })
        .await;
    assert!(matches!(program.hear().await, Some(Told::Kept { name }) if name == "_machinekey"));
    drop(program);
    let folder = server.folder.path().join("address");
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
    let mut sealed = 0;
    for file in std::fs::read_dir(&folder).unwrap().flatten() {
        if file.file_type().unwrap().is_file() {
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600, "{file:?}");
            let bytes = std::fs::read(file.path()).unwrap();
            assert!(
                !bytes.windows(secret.len()).any(|part| part == secret.as_bytes()),
                "{file:?}"
            );
            sealed += usize::from(file.file_name() == "program.sealed");
        }
    }
    assert_eq!(sealed, 1);
    let (_, told) = Program::starts(&server).await;
    assert!(matches!(told, Some(Told::Work { state, .. }) if state.get("_machinekey").is_some_and(|v| v == secret)));

    server.task.abort();
    std::fs::remove_file(server.folder.path().join("key.tink")).unwrap();
    server = serve(server.folder, None).await;
    let (_, told) = Program::starts(&server).await;
    assert!(matches!(told, Some(Told::Work { state, .. }) if state.is_empty()));
}

#[tokio::test]
async fn turning_it_off_stops_the_program_and_forgets_the_sign_in() {
    let server = serve(tempfile::tempdir().unwrap(), None).await;
    server.address.turn(Some(Reach::Public)).unwrap();
    let (mut program, _) = Program::starts(&server).await;
    program
        .say(&Said::Keep {
            name: "profile".to_owned(),
            value: Some("x".to_owned()),
        })
        .await;
    program.hear().await;
    server.address.turn(None).unwrap();
    assert_eq!(program.hear().await, Some(Told::Stop { forget: true }));
    let folder = server.folder.path().join("address");
    assert!(!folder.join("program.sealed").exists());
    assert!(!folder.join(WANTED_FILE).exists());
    assert_eq!(server.address.status().phase, Phase::Off);
    let late = serde_json::to_vec(&Said::Keep {
        name: "profile".to_owned(),
        value: Some("late".to_owned()),
    });
    drop(program.to.write_all(&late.unwrap()).await);
    drop(program.to.write_all(b"\n").await);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!folder.join("program.sealed").exists());
}

#[tokio::test]
async fn an_address_the_person_already_has_keeps_the_program_out() {
    let server = serve(tempfile::tempdir().unwrap(), Some("https://books.example.com")).await;
    let mut person = Program::connect(&server).await;
    person
        .say(&Said::Turn {
            reach: Some(Reach::Private),
        })
        .await;
    assert_eq!(person.hear().await, Some(Told::Refused(Refusal::AddressExists)));
    let (_, told) = Program::starts(&server).await;
    assert_eq!(told, Some(Told::Stop { forget: false }));
    let folder = server.folder.path().join("address");
    assert!(!folder.join(KEPT_FILE).exists() && !folder.join(WANTED_FILE).exists());
    assert_eq!(server.changes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn an_impossible_report_changes_nothing() {
    let server = serve(tempfile::tempdir().unwrap(), None).await;
    server.address.turn(Some(Reach::Private)).unwrap();
    let (mut program, _) = Program::starts(&server).await;
    for wrong in [
        Report {
            link: Some("https://example.com/a/1".to_owned()),
            ..report(Phase::SignIn)
        },
        Report {
            origin: Some("https://books.example.com".to_owned()),
            ..report(Phase::Ready)
        },
    ] {
        program.say(&Said::Now(wrong)).await;
    }
    program.say(&Said::Now(report(Phase::Certificate))).await;
    until("the sound report arrives", || {
        server.address.status().phase == Phase::Certificate
    })
    .await;
    let status = server.address.status();
    assert_eq!((status.link, status.origin), (None, None));
    assert_eq!(server.changes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn trouble_keeps_the_address_and_says_what_is_wrong() {
    let server = serve(tempfile::tempdir().unwrap(), None).await;
    server.address.turn(Some(Reach::Private)).unwrap();
    let (mut program, _) = Program::starts(&server).await;
    program.say(&Said::Now(report(Phase::Ready))).await;
    until("it is ready", || server.address.status().phase == Phase::Ready).await;
    program
        .say(&Said::Now(Report {
            trouble: Some(Trouble::ServiceUnreachable),
            ..report(Phase::Trouble)
        }))
        .await;
    until("trouble shows", || server.address.status().phase == Phase::Trouble).await;
    let status = server.address.status();
    assert_eq!(status.trouble, Some(Trouble::ServiceUnreachable));
    assert_eq!(status.origin.as_deref(), Some(ORIGIN));
}

#[tokio::test]
async fn a_visitor_is_let_in_only_after_a_whole_introduction() {
    let folder = tempfile::tempdir().unwrap();
    let mut visitors = Visitors::at(folder.path().join("address")).unwrap();
    let socket = folder.path().join("address").join(VISITOR_SOCKET);
    for wrong in [&b"\x00\x02{}"[..], b"\xff\xff", b"GET / HTTP/1.1\r\n\r\n"] {
        let mut stream = UnixStream::connect(&socket).await.unwrap();
        stream.write_all(wrong).await.unwrap();
        stream.shutdown().await.unwrap();
        let mut left = Vec::new();
        drop(stream.read_to_end(&mut left).await);
        assert_eq!(left, Vec::<u8>::new());
    }
    let mut stream = UnixStream::connect(&socket).await.unwrap();
    let said = serde_json::to_vec(&Visitor::Internet).unwrap();
    stream.write_u16(u16::try_from(said.len()).unwrap()).await.unwrap();
    stream.write_all(&said).await.unwrap();
    stream.write_all(b"GET /").await.unwrap();
    let (mut inside, visitor) = visitors.next().await.unwrap();
    assert_eq!(visitor, Visitor::Internet);
    let mut first = [0; 5];
    inside.read_exact(&mut first).await.unwrap();
    assert_eq!(&first, b"GET /");
}

#[tokio::test]
async fn a_folder_with_a_very_long_path_works_too() {
    let folder = tempfile::tempdir().unwrap();
    let deep = folder.path().join("a-rather-long-name".repeat(6)).join("address");
    let _visitors = Visitors::at(deep.clone()).unwrap();
    assert!(deep.join(VISITOR_SOCKET).as_os_str().len() > 108);
    assert!(deep.join(VISITOR_SOCKET).exists());
}
