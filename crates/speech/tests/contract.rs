#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

use std::sync::Arc;

use rusqlite::Connection;
use wordperch_speech::{Endpoint, Speech};
use wordperch_speech_api::contract::{Bench, KEY};
use wordperch_speech_api::{Service, speech_choices_contract, speech_contract, speech_receipts_contract};
use wordperch_store::{Sqlite, migrations};
use wordperch_testkit::speech::SpeechService;

async fn bench() -> (Bench, ()) {
    let service = SpeechService::start().await.expect("a speech service");
    let chosen = Service {
        address: service.address().to_owned(),
        ..Service::default()
    };
    let endpoint = Endpoint::new(&chosen, Some(KEY)).expect("an endpoint");
    let bench = Bench {
        speaker: Arc::new(endpoint),
        service: Arc::new(service),
    };
    (bench, ())
}

speech_contract!(bench);

fn fresh() -> Connection {
    let db = Connection::open_in_memory().expect("a database");
    for migration in migrations() {
        db.execute_batch(migration.sql).expect("a migration");
    }
    db.execute_batch(
        "INSERT INTO library_reader(id, name, key_ciphertext, active, key_in_vault) VALUES('ann','Ann',x'01',1,1),('bob','Bob',x'01',1,1);
         INSERT INTO library_series(id) VALUES('tide'),('lantern');",
    )
    .expect("two readers and two books");
    db
}

speech_choices_contract!(Sqlite, Speech, fresh());
speech_receipts_contract!(Sqlite, Speech, fresh());
