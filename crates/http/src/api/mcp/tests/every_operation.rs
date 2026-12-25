mod doors;
mod moments;
mod others;

use std::time::Duration;

use axum::body::{Body, to_bytes};
use futures_util::StreamExt as _;
use wordperch_accounts_api::standing::{Caller, Standing as _};
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_contract::contract::{Display, Method as Verb, Operation, PathItem};
use wordperch_crypto::tokens::verifier;
use wordperch_permissions_api::{Administration, Ask, Of, Permission, Permissions as _, SignedIn, Through};

use super::*;
use crate::Tested;

const PATIENCE: Duration = Duration::from_secs(120);
const QUIET: Duration = Duration::from_secs(5);
const READER_SESSION: &str = "kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk";
const ADMINISTRATION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TV: &str = "ttttttttttttttttttttttttttttttttttttttttttt";
const SCOPED: &str = "wpk_sssssssssssssssssssssssssssssssssssssssssss";
const SIGNED_IN: [(&str, &str); 1] = [("cookie", "wordperch-reader=kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk")];
const WITH_ADMINISTRATION: [(&str, &str); 1] = [(
    "cookie",
    "wordperch-reader=kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk; wordperch-owner=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
)];
const ADMINISTRATION_ALONE: [(&str, &str); 1] =
    [("cookie", "wordperch-owner=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")];
const ON_THE_TV: [(&str, &str); 1] = [(
    "cookie",
    "wordperch-display=ttttttttttttttttttttttttttttttttttttttttttt",
)];
const WITH_THE_KEY: [(&str, &str); 1] = [(
    "authorization",
    "Bearer wpk_sssssssssssssssssssssssssssssssssssssssssss",
)];

const ENDS_OTHER_SIGN_INS_FROM_A_TRUSTED_DEVICE: &str = "signOutMyOtherDevices";
const ANSWERED_BEFORE_THE_API: &str = "release";

type Headers = &'static [(&'static str, &'static str)];

struct Standing {
    name: &'static str,
    sql: &'static str,
    headers: Headers,
}

const LINKED: &str = "INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',1);
    INSERT INTO admin_trusted_device(verifier,trusted_at) SELECT verifier,1 FROM reader_session;";
const OPENED: &str = "INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',1);
    INSERT INTO admin_trusted_device(verifier,trusted_at) SELECT verifier,1 FROM reader_session;
    INSERT INTO admin_session SELECT verifier,expiry FROM asked_administration;
    INSERT INTO admin_session_device SELECT a.verifier,s.verifier FROM asked_administration a, reader_session s;";
const BY_CODE: &str = "INSERT INTO admin_session SELECT verifier,expiry FROM asked_administration;";

const EXPIRED: &str = "INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',1);
    INSERT INTO admin_trusted_device(verifier,trusted_at) SELECT verifier,1 FROM reader_session;
    INSERT INTO admin_session SELECT verifier,1 FROM asked_administration;
    INSERT INTO admin_session_device SELECT a.verifier,s.verifier FROM asked_administration a, reader_session s;";
const FROM_ANOTHER_SIGN_IN: &str = "INSERT INTO admin_account(principal_id,linked_at) VALUES('r1',1);
    INSERT INTO reader_session VALUES(zeroblob(32),'r1',9999999999);
    INSERT INTO admin_trusted_device(verifier,trusted_at) VALUES(zeroblob(32),1);
    INSERT INTO admin_session SELECT verifier,expiry FROM asked_administration;
    INSERT INTO admin_session_device SELECT verifier,zeroblob(32) FROM asked_administration;";

const NOT_OPEN: [Standing; 3] = [
    Standing {
        name: "admin-expired",
        sql: EXPIRED,
        headers: &WITH_ADMINISTRATION,
    },
    Standing {
        name: "admin-revoked",
        sql: LINKED,
        headers: &WITH_ADMINISTRATION,
    },
    Standing {
        name: "opened-by-another-sign-in",
        sql: FROM_ANOTHER_SIGN_IN,
        headers: &WITH_ADMINISTRATION,
    },
];

const STANDINGS: [Standing; 18] = [
    Standing {
        name: "nobody",
        sql: "",
        headers: &[],
    },
    Standing {
        name: "reader",
        sql: "",
        headers: &SIGNED_IN,
    },
    Standing {
        name: "no-download",
        sql: "UPDATE reader_permission SET download=0;",
        headers: &SIGNED_IN,
    },
    Standing {
        name: "no-upload",
        sql: "UPDATE reader_permission SET upload=0;",
        headers: &SIGNED_IN,
    },
    Standing {
        name: "no-details",
        sql: "UPDATE reader_permission SET metadata=0;",
        headers: &SIGNED_IN,
    },
    Standing {
        name: "no-ai",
        sql: "UPDATE reader_permission SET intelligence=0;",
        headers: &SIGNED_IN,
    },
    Standing {
        name: "admin-closed",
        sql: LINKED,
        headers: &SIGNED_IN,
    },
    Standing {
        name: "admin-open",
        sql: OPENED,
        headers: &WITH_ADMINISTRATION,
    },
    Standing {
        name: "code-and-reader",
        sql: BY_CODE,
        headers: &WITH_ADMINISTRATION,
    },
    Standing {
        name: "code-alone",
        sql: BY_CODE,
        headers: &ADMINISTRATION_ALONE,
    },
    Standing {
        name: "tv",
        sql: "",
        headers: &ON_THE_TV,
    },
    Standing {
        name: "tv-no-ai",
        sql: "UPDATE reader_permission SET intelligence=0;",
        headers: &ON_THE_TV,
    },
    Standing {
        name: "key-library",
        sql: "UPDATE api_key SET scopes='library:read';",
        headers: &WITH_THE_KEY,
    },
    Standing {
        name: "key-notes-read",
        sql: "UPDATE api_key SET scopes='notes:read';",
        headers: &WITH_THE_KEY,
    },
    Standing {
        name: "key-notes-write",
        sql: "UPDATE api_key SET scopes='notes:write';",
        headers: &WITH_THE_KEY,
    },
    Standing {
        name: "key-progress",
        sql: "UPDATE api_key SET scopes='progress:read';",
        headers: &WITH_THE_KEY,
    },
    Standing {
        name: "key-server",
        sql: "UPDATE api_key SET scopes='admin',principal_id=NULL;",
        headers: &WITH_THE_KEY,
    },
    Standing {
        name: "key-revoked",
        sql: "UPDATE api_key SET revoked_at=1;",
        headers: &WITH_THE_KEY,
    },
];

fn standing_world(standing: &Standing) -> World {
    let world = World::new();
    world.read_into_the_second_chapter();
    let later = now() + 3600;
    for (sql, token) in [
        ("INSERT INTO reader_session VALUES(?,'r1',?)", READER_SESSION),
        ("INSERT INTO asked_administration VALUES(?,?)", ADMINISTRATION),
        (
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at)
             VALUES('6f1c0000-0000-4000-8000-000000000001','r1','TV',?,?)",
            TV,
        ),
        (
            "INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,scopes,created_at,expires_at)
             VALUES('k1','r1','script','Key','ssss',?,'library:read',1,?)",
            SCOPED,
        ),
    ] {
        world
            .db
            .execute_batch("CREATE TEMP TABLE IF NOT EXISTS asked_administration(verifier BLOB, expiry INTEGER)")
            .unwrap();
        world
            .db
            .execute(sql, rusqlite::params![verifier(token).as_slice(), later])
            .unwrap();
    }
    world
        .db
        .execute_batch(&format!(
            "UPDATE installation SET owner='Ada';
             UPDATE session_device SET kind='phone';
             INSERT INTO reader_permission(principal_id,updated_at) VALUES('r1',1);
             INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
             VALUES('r1','ada','x',randomblob(32),1,1);
             INSERT INTO account_session SELECT verifier FROM reader_session;
             {}",
            standing.sql
        ))
        .unwrap();
    world
}

fn filled(path: &str) -> String {
    path.split('/')
        .map(|part| match part {
            "{edition}" => "e1",
            "{id}" | "{book}" => LANTERN,
            other if other.starts_with('{') => "x",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("/")
}

async fn answer(world: &World, verb: Verb, path: &str, headers: Headers) -> String {
    let mut asked = axum::http::Request::builder()
        .method(verb.key().to_uppercase().as_str())
        .uri(filled(path))
        .header("origin", ORIGIN)
        .header("content-type", "application/json");
    for (name, value) in headers {
        asked = asked.header(*name, *value);
    }
    let body = if matches!(verb, Verb::Get) {
        Body::empty()
    } else {
        Body::from("{}")
    };
    let reply = Box::pin(world.api.serve(asked.body(body).unwrap()));
    let reply = tokio::time::timeout(PATIENCE, reply)
        .await
        .unwrap_or_else(|_| panic!("{verb:?} {path} gave no answer"));
    let Ok(reply) = reply else {
        return "unhandled".to_owned();
    };
    let status = reply.status().as_u16();
    if status < 400 {
        return status.to_string();
    }
    let body = to_bytes(reply.into_body(), 1 << 20).await.unwrap_or_default();
    let code = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|body| body["code"].as_str().map(str::to_owned))
        .unwrap_or_default();
    format!("{status} {code}")
}

async fn sent(world: &World, method: &str, path: &str, headers: &[(&str, &str)], body: &Value) -> (u16, String) {
    let mut asked = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("origin", ORIGIN)
        .header("content-type", "application/json");
    for (name, value) in headers {
        asked = asked.header(*name, *value);
    }
    let sent = asked.body(Body::from(body.to_string())).unwrap();
    let reply = Box::pin(world.api.serve(sent));
    let reply = tokio::time::timeout(PATIENCE, reply)
        .await
        .unwrap_or_else(|_| panic!("{method} {path} gave no answer"));
    let Ok(reply) = reply else {
        return (0, String::new());
    };
    let status = reply.status().as_u16();
    let mut stream = reply.into_body().into_data_stream();
    let mut bytes = Vec::new();
    while let Ok(Some(Ok(part))) = tokio::time::timeout(QUIET, stream.next()).await {
        bytes.extend_from_slice(&part);
        assert!(bytes.len() < 1 << 22, "{method} {path} said too much");
    }
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

type Said = Vec<(&'static str, &'static Operation, String)>;

fn in_parts<T: Send>(ask: impl Fn(&[&'static PathItem]) -> T + Sync) -> Vec<T> {
    let paths = wordperch_contract::operations::paths();
    std::thread::scope(|scope| {
        let running: Vec<_> = paths
            .chunks(paths.len().div_ceil(4))
            .map(|part| scope.spawn(|| ask(part)))
            .collect();
        running.into_iter().map(|thread| thread.join().unwrap()).collect()
    })
}

fn answers(standing: &Standing) -> Said {
    in_parts(|part| answers_to(standing, part))
        .into_iter()
        .flatten()
        .collect()
}

fn finish(runtime: tokio::runtime::Runtime, world: World) {
    let entered = runtime.enter();
    drop(world);
    drop(entered);
    runtime.shutdown_timeout(Duration::from_secs(30));
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

fn answers_to(standing: &Standing, paths: &[&'static PathItem]) -> Said {
    let runtime = runtime();
    let mut out = Vec::new();
    let mut world = standing_world(standing);
    for item in paths {
        for operation in item.operations {
            let said = runtime.block_on(answer(&world, operation.method, item.path, standing.headers));
            if !matches!(operation.method, Verb::Get) && *said < *"4" {
                world = standing_world(standing);
            }
            out.push((item.path, operation, said));
        }
    }
    finish(runtime, world);
    out
}

fn all(standings: &[&Standing]) -> Vec<Said> {
    std::thread::scope(|scope| {
        let running: Vec<_> = standings
            .iter()
            .map(|standing| scope.spawn(|| answers(standing)))
            .collect();
        running.into_iter().map(|thread| thread.join().unwrap()).collect()
    })
}

fn named(name: &str) -> &'static Standing {
    STANDINGS.iter().find(|standing| standing.name == name).unwrap()
}

fn refused(said: &str) -> bool {
    said.starts_with("401") || said.starts_with("403")
}

fn needs_an_admin_or_their_device(operation: &Operation) -> bool {
    operation.needs.permission() == Some(Permission::OpenAdministration)
        || operation.id == ENDS_OTHER_SIGN_INS_FROM_A_TRUSTED_DEVICE
}

fn administers(operation: &Operation) -> bool {
    operation.needs.permission().is_some_and(Permission::administers)
}

#[test]
fn an_admin_may_do_everything_a_reader_may_whether_administration_is_open_or_closed() {
    let said = all(&[named("reader"), named("admin-closed"), named("admin-open")]);
    let [reader, closed, open] = &said[..] else {
        unreachable!("three standings")
    };
    let mut wrong = Vec::new();
    for (((path, operation, reader), (_, _, closed)), (_, _, open)) in reader.iter().zip(closed).zip(open) {
        let line = format!("{} {path}: {reader} / {closed} / {open}", operation.id);
        if administers(operation) {
            if reader != "403 owner_required" || closed != "403 owner_required" || open == "403 owner_required" {
                wrong.push(line);
            }
        } else if needs_an_admin_or_their_device(operation) {
            if !refused(reader) || refused(closed) || refused(open) {
                wrong.push(line);
            }
        } else if refused(reader) != refused(closed) || (refused(open) && !refused(reader)) {
            wrong.push(line);
        }
    }
    assert!(reader.len() > 400, "only {} operations were asked", reader.len());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_reader_is_refused_only_what_administers() {
    let said = answers(named("reader"));
    let wrong: Vec<String> = said
        .iter()
        .filter(|(_, operation, said)| {
            !administers(operation) && operation.needs.permission().is_some() && refused(said)
        })
        .filter(|(path, operation, _)| {
            !path.starts_with("/api/v2/display") && !needs_an_admin_or_their_device(operation)
        })
        .map(|(path, operation, said)| format!("{} {path}: {said}", operation.id))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_switch_that_is_off_refuses_exactly_what_it_names() {
    const SWITCHES: [(&str, Permission); 5] = [
        ("no-download", Permission::Download),
        ("no-upload", Permission::Upload),
        ("no-details", Permission::EditDetails),
        ("no-ai", Permission::UseAi),
        ("tv-no-ai", Permission::UseAi),
    ];
    let mut standings: Vec<&Standing> = SWITCHES.iter().map(|(name, _)| named(name)).collect();
    standings.extend([named("reader"), named("tv")]);
    let mut said = all(&standings);
    let (tv, reader) = (said.pop().unwrap(), said.pop().unwrap());
    let mut wrong = Vec::new();
    for ((name, permission), off) in SWITCHES.iter().zip(said) {
        let on = if name.starts_with("tv") { &tv } else { &reader };
        for ((path, operation, on), (_, _, off)) in on.iter().zip(&off) {
            let named = operation.needs.permission() == Some(*permission) && !refused(on);
            let content_of_a_book = *permission == Permission::Download && off == "403 download_denied";
            let edit_of_a_librarys_book = *permission == Permission::EditDetails
                && ["takeBackOwnCover", "chooseDrawnCover", "restoreBookDetail"].contains(&operation.id)
                && off == "403 permission_denied";
            let right = if named {
                off == "403 permission_denied"
            } else {
                content_of_a_book || edit_of_a_librarys_book || refused(off) == refused(on)
            };
            if !right {
                wrong.push(format!("{name}: {} {path}: {on} / {off}", operation.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_list_shows_exactly_the_libraries_the_decision_allows() {
    type Accounts = <Tested as Services>::AccountsUpstream;
    type Standings = <Tested as Services>::AccountsStanding;
    type Decision = <Tested as Services>::Permissions;
    let world = standing_world(named("reader"));
    let sections = ["10", "11", "@files", "@second/10"].map(str::to_owned);
    for given in [
        None,
        Some("[]"),
        Some(r#"["10"]"#),
        Some(r#"["11","@second/10"]"#),
        Some(r#"["@/@files"]"#),
        Some(r#"["@files"]"#),
    ] {
        world
            .db
            .execute(
                "UPDATE reader_permission SET libraries=? WHERE principal_id='r1'",
                [given],
            )
            .unwrap();
        let person = Standings::person(&world.db, Caller::Known("r1"), 1).unwrap().unwrap();
        let who = SignedIn {
            person: Some(person),
            through: Through::App,
            administration: Administration::Closed,
        };
        let decided: Vec<String> = sections
            .iter()
            .filter(|id| {
                let library = if id.starts_with('@') {
                    format!("@/{id}")
                } else {
                    (*id).clone()
                };
                Decision::allows(&Ask {
                    of: Of::Library(&library),
                    ..Ask::own(&who, Permission::ReadLibrary)
                })
            })
            .cloned()
            .collect();
        let libraries = who.person.as_ref().and_then(|person| person.libraries.as_deref());
        let listed = Accounts::scoped_sections(libraries, "native-folders", &sections);
        assert_eq!(listed, decided, "{given:?}");
    }
}

#[test]
fn nobody_and_the_server_code_reach_only_what_is_theirs() {
    let said = all(&[named("nobody"), named("code-alone")]);
    let mut wrong = Vec::new();
    for ((path, operation, nobody), (_, _, code)) in said[0].iter().zip(&said[1]) {
        let right = match (operation.needs.permission(), administers(operation)) {
            (None, _) => true,
            (Some(_), true) => nobody == "403 owner_required" && code != "403 owner_required",
            (Some(Permission::UsePlugins), false) => nobody == "401 sign_in_required",
            (Some(_), false) => nobody == "401 sign_in_required" && code == "401 sign_in_required",
        };
        if !right {
            wrong.push(format!("{} {path}: {nobody} / {code}", operation.id));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn administration_that_expired_was_revoked_or_belongs_to_another_sign_in_opens_nothing() {
    let standings: Vec<&Standing> = NOT_OPEN.iter().collect();
    for (standing, said) in NOT_OPEN.iter().zip(all(&standings)) {
        let opened: Vec<String> = said
            .iter()
            .filter(|(_, operation, said)| administers(operation) && said != "403 owner_required")
            .map(|(path, operation, said)| format!("{} {path}: {said}", operation.id))
            .collect();
        assert!(opened.is_empty(), "{}: {opened:#?}", standing.name);
    }
}

#[test]
fn a_tv_reaches_only_what_is_for_tvs() {
    let mut wrong = Vec::new();
    for (path, operation, said) in answers(named("tv")) {
        let for_tvs = operation.display == Display::Same || path.starts_with("/api/v2/display");
        if operation.needs.permission().is_some() && !for_tvs && !refused(&said) {
            wrong.push(format!("{} {path}: {said}", operation.id));
        }
        if operation.id.starts_with("pluginEndpoint") && said != "404 plugin_endpoint_not_found" {
            wrong.push(format!("{} {path}: {said}", operation.id));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_key_reaches_only_the_operations_in_its_scope() {
    const KEYS: [(&str, &str); 5] = [
        ("key-library", "library:read"),
        ("key-notes-read", "notes:read"),
        ("key-notes-write", "notes:write"),
        ("key-progress", "progress:read"),
        ("key-server", "admin"),
    ];
    let mut standings: Vec<&Standing> = KEYS.iter().map(|(name, _)| named(name)).collect();
    standings.push(named("key-revoked"));
    let mut said = all(&standings);
    let revoked = said.pop().unwrap();
    let reached: Vec<_> = revoked
        .iter()
        .filter(|(_, operation, said)| operation.id != ANSWERED_BEFORE_THE_API && said != "401 api_key_invalid")
        .map(|(path, _, said)| format!("{path}: {said}"))
        .collect();
    assert!(reached.is_empty(), "{reached:#?}");
    let mut wrong = Vec::new();
    for ((_, scope), said) in KEYS.iter().zip(said) {
        for (path, operation, said) in said {
            if operation.id == ANSWERED_BEFORE_THE_API {
                continue;
            }
            let inside = operation.needs.scope().is_some_and(|opened| opened.name() == *scope);
            if inside == (said == "403 api_key_scope") {
                wrong.push(format!("{scope}: {} {path}: {said}", operation.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
