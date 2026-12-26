use std::net::TcpListener;

use super::*;

const LONG_ENOUGH: Duration = Duration::from_secs(25);
const CERTAINLY: Duration = Duration::from_secs(90);

fn callers(server: &mut Server, trap: &TcpListener, rehearsal: bool) -> usize {
    let place = format!("http://{}", trap.local_addr().unwrap());
    let mut command = server.command(&[]);
    command
        .env("WORDPERCH_UPDATE_URL", format!("{place}/releases"))
        .env("WORDPERCH_KAVITA_URL", &place)
        .env_remove("WORDPERCH_UPDATE_CHECK")
        .env_remove("WORDPERCH_OUTSIDE_SOURCES")
        .env_remove("WORDPERCH_NIGHTLY_BACKUPS")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if rehearsal {
        command.env("WORDPERCH_REHEARSAL", "1");
    }
    server.process = Some(command.spawn().unwrap());
    server.until("the server answers", || {
        server
            .try_ask("GET", "setup/status", None, None)
            .is_some_and(|reply| reply.status == 200)
    });
    let begun = Instant::now();
    let mut counted = 0;
    let limit = if rehearsal { LONG_ENOUGH } else { CERTAINLY };
    while begun.elapsed() < limit {
        match trap.accept() {
            Ok(_) => counted += 1,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => pause(),
            Err(error) => panic!("{error}"),
        }
        if counted > 0 && !rehearsal {
            break;
        }
    }
    server.stop();
    counted
}

#[test]
fn a_server_tried_on_a_copy_calls_nobody() {
    let trap = TcpListener::bind("127.0.0.1:0").unwrap();
    trap.set_nonblocking(true).unwrap();
    let mut server = Server::claimed();
    server.stop();
    let place = trap.local_addr().unwrap();
    server.sql(&format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c3',3,'http://{place}');
         INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
           VALUES('c3','far','Far','elsewhere',2,x'02',1);"
    ));
    assert_eq!(callers(&mut server, &trap, true), 0, "a rehearsal reached out");
    assert!(
        callers(&mut server, &trap, false) > 0,
        "the same server does call when it is in use"
    );
}

#[test]
fn a_second_server_on_the_same_data_is_refused() {
    let server = Server::claimed();
    let port = wordperch_testkit::port::unclaimed().to_string();
    let second = server
        .command(&[])
        .env("WORDPERCH_PORT", port)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(!second.status.success());
    let said = String::from_utf8_lossy(&second.stderr).into_owned();
    assert!(said.contains("another WordPerch server already runs on"), "{said}");
}
