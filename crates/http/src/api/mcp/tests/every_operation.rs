use std::fmt::Write as _;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use wordperch_contract::contract::Method as Verb;
use wordperch_crypto::tokens::verifier;

use super::*;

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

type Headers = &'static [(&'static str, &'static str)];

struct Standing {
    name: &'static str,
    sql: &'static str,
    headers: Headers,
}

const LINKED: &str = "INSERT INTO admin_account(singleton,principal_id,linked_at) VALUES(1,'r1',1);
    INSERT INTO admin_trusted_device(verifier,trusted_at) SELECT verifier,1 FROM reader_session;";
const OPENED: &str = "INSERT INTO admin_account(singleton,principal_id,linked_at) VALUES(1,'r1',1);
    INSERT INTO admin_trusted_device(verifier,trusted_at) SELECT verifier,1 FROM reader_session;
    INSERT INTO admin_session SELECT verifier,expiry FROM asked_administration;
    INSERT INTO admin_session_device SELECT a.verifier,s.verifier FROM asked_administration a, reader_session s;";
const BY_CODE: &str = "INSERT INTO admin_session SELECT verifier,expiry FROM asked_administration;";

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
    let Ok(reply) = tokio::time::timeout(Duration::from_secs(8), reply).await else {
        return "waits".to_owned();
    };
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

fn answers(standing: &Standing) -> String {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let mut out = String::new();
    let mut world = standing_world(standing);
    for item in wordperch_contract::operations::paths() {
        for operation in item.operations {
            let said = runtime.block_on(answer(&world, operation.method, item.path, standing.headers));
            if said == "waits" {
                println!("{} waits as {}", operation.id, standing.name);
            }
            writeln!(out, "{}\t{}\t{said}", standing.name, operation.id).unwrap();
            if !matches!(operation.method, Verb::Get) && said < "4".to_owned() {
                world = standing_world(standing);
            }
        }
    }
    runtime.shutdown_background();
    out
}

#[test]
fn write_down_every_answer() {
    let Ok(file) = std::env::var("EVERY_ANSWER") else {
        return;
    };
    let all: Vec<String> = std::thread::scope(|scope| {
        let running: Vec<_> = STANDINGS
            .iter()
            .map(|standing| scope.spawn(|| answers(standing)))
            .collect();
        running.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    std::fs::write(file, all.concat()).unwrap();
}
