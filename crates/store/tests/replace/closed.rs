use super::withdrawn::{LATER, back_up, effects, restore};
use super::*;

#[path = "doors.rs"]
mod doors;

pub(super) const OPEN: &str = "INSERT INTO reader_shelf(id,principal_id,kind,name,shared,position,created_at,updated_at)
      VALUES('shelf-lent','ann','collection','Lent',1,1,1,1),('shelf-kept','ann','collection','Kept',0,2,1,1),
        ('shelf-gone','cal','collection','Gone',1,1,1,1);
    INSERT INTO ai_book_policy VALUES('ann','series',0,3),('cal','series',1,1);
    INSERT INTO ai_preference VALUES('ann',4,'{\"localOnly\":false,\"openRouterFreeOnly\":false,\"openRouterFreeAcceptedAt\":9,\"defaultModel\":\"m\",\"lookForBooks\":true}'),
        ('cal',2,'{\"keepNotes\":false}');
    INSERT INTO reader_ai_agreement VALUES('ann','one',printf('%064d',1),1,1),('ann','two',printf('%064d',2),1,1),('cal','one',printf('%064d',1),1,1);
    INSERT INTO reader_spend_consent VALUES('ann','one',500,9000,'USD',1,1),('ann','two',NULL,NULL,'USD',1,1),('cal','one',100,200,'USD',1,1);
    INSERT INTO speech_consent VALUES('ann','one','here',1),('ann','two','here',1),('cal','one','here',1);
    INSERT INTO voice_consent(principal_id,agent,destination,given_at,saves) VALUES('ann','one','here',1,1),('ann','two','here',1,1),('cal','one','here',1,0);
    INSERT INTO source_agreement VALUES('books','[\"a\"]'),('people','[\"b\"]');
    INSERT INTO plugin_reader_choice VALUES('ann','lamp',1),('ann','bell',1);
    INSERT INTO automation(id,principal_id,target,label,events,config,paused,created_at,updated_at)
      VALUES('a-on','ann','webhook','On','[\"x\",\"y\"]','{}',0,1,1),('a-off','ann','webhook','Off','[\"x\"]','{}',0,1,1),
        ('a-gone','ann','webhook','Gone','[\"x\"]','{}',0,1,1),('a-rest','ann','webhook','Rest','[\"x\"]','{}',1,1,1);
    INSERT INTO screen_works(id,kind,title,name,added_at) VALUES('film','FILM','Film','film',1);";

const CLOSED: &str = "UPDATE reader_shelf SET shared=0 WHERE id='shelf-lent'; UPDATE reader_shelf SET shared=1 WHERE id='shelf-kept';
    DELETE FROM reader_shelf WHERE id='shelf-gone';
    UPDATE ai_book_policy SET private=1-private,revision=revision+1;
    UPDATE ai_preference SET revision=9,settings='{\"keepNotes\":false}' WHERE principal_id='ann';
    UPDATE ai_preference SET revision=9,settings='{\"localOnly\":false,\"lookForBooks\":false}' WHERE principal_id='cal';
    DELETE FROM reader_ai_agreement WHERE provider='two'; UPDATE reader_ai_agreement SET disclosure=printf('%064d',9) WHERE principal_id='cal';
    DELETE FROM reader_spend_consent WHERE provider='two'; UPDATE reader_spend_consent SET per_task=900,daily=1000 WHERE principal_id='ann';
    UPDATE reader_spend_consent SET per_task=50,daily=400 WHERE principal_id='cal';
    DELETE FROM speech_consent WHERE speaker='two'; UPDATE speech_consent SET destination='there' WHERE principal_id='cal';
    DELETE FROM voice_consent WHERE agent='two'; UPDATE voice_consent SET saves=1-saves;
    DELETE FROM source_agreement WHERE source='people';
    DELETE FROM plugin_reader_choice WHERE plugin_id='bell';
    UPDATE automation SET paused=1 WHERE id='a-off'; UPDATE automation SET paused=0 WHERE id='a-rest';
    UPDATE automation SET events='[\"y\",\"z\"]' WHERE id='a-on'; DELETE FROM automation WHERE id='a-gone';
    INSERT INTO watch_off_tv VALUES('ann','film');";

fn opened(install: &Install) -> PathBuf {
    install.sql(OPEN);
    back_up(install)
}

fn after_closing() -> Install {
    let install = Install::new();
    let backup = opened(&install);
    install.sql(CLOSED);
    restore(&install, &backup);
    install
}

fn shared(install: &Install) -> Vec<String> {
    install.list("SELECT id FROM reader_shelf WHERE shared=1 ORDER BY id")
}

fn consents(install: &Install) -> Vec<String> {
    install.list(
        "SELECT 'agreement '||principal_id||' '||provider FROM reader_ai_agreement
         UNION ALL SELECT 'spend '||principal_id||' '||provider||' '||coalesce(per_task||' '||daily,'') FROM reader_spend_consent
         UNION ALL SELECT 'speech '||principal_id||' '||speaker FROM speech_consent
         UNION ALL SELECT 'voice '||principal_id||' '||agent||' '||saves FROM voice_consent
         UNION ALL SELECT 'source '||source FROM source_agreement ORDER BY 1",
    )
}

#[test]
fn a_collection_no_longer_shared_stays_unshared() {
    assert_eq!(shared(&after_closing()), Vec::<String>::new());
}

#[test]
fn a_book_kept_from_ai_on_either_side_stays_kept_from_it() {
    let install = after_closing();
    let kept = install.list("SELECT principal_id FROM ai_book_policy WHERE private=1 ORDER BY 1");
    assert_eq!(kept, ["ann", "cal"]);
    let since = install.list("SELECT principal_id FROM ai_book_hidden ORDER BY 1");
    assert_eq!(since, ["ann", "cal"]);
}

#[test]
fn a_book_kept_from_ai_that_the_backup_says_nothing_about_stays_kept_from_it() {
    let install = Install::new();
    install.sql("INSERT INTO ai_book_policy VALUES('ann','series',1,1)");
    restore(&install, &install.backup());
    assert_eq!(
        install.list("SELECT principal_id||' '||private FROM ai_book_policy"),
        ["ann 1"]
    );
}

#[test]
fn a_withdrawn_or_changed_consent_does_not_come_back() {
    assert_eq!(
        consents(&after_closing()),
        [
            "agreement ann one",
            "source books",
            "speech ann one",
            "spend ann one 500 1000",
            "spend cal one 50 200",
            "voice ann one 0",
            "voice cal one 0",
        ]
    );
}

#[test]
fn what_ai_may_use_is_the_stricter_of_both() {
    let install = after_closing();
    let of = |reader: &str, name: &str| {
        install
            .list(&format!(
                "SELECT CAST(coalesce(json_extract(settings,'$.{name}'),'-') AS TEXT) FROM ai_preference WHERE principal_id='{reader}'"
            ))
            .concat()
    };
    for name in ["localOnly", "openRouterFreeOnly", "openRouterFreeAcceptedAt"] {
        assert!(["-", "1"].contains(&of("ann", name).as_str()), "{name}");
        assert!(["-", "1"].contains(&of("cal", name).as_str()), "{name}");
    }
    assert_eq!(
        (of("ann", "keepNotes"), of("cal", "keepNotes")),
        ("0".into(), "0".into())
    );
    assert_eq!(
        (of("ann", "lookForBooks"), of("cal", "lookForBooks")),
        ("-".into(), "0".into())
    );
    assert_eq!(of("ann", "defaultModel"), "m");
}

#[test]
fn what_sends_a_readers_events_elsewhere_stays_off() {
    let install = after_closing();
    assert_eq!(
        install.list("SELECT id||' '||paused||' '||events FROM automation ORDER BY id"),
        [
            "a-gone 1 [\"x\"]",
            "a-off 1 [\"x\"]",
            "a-on 0 [\"y\"]",
            "a-rest 1 [\"x\"]"
        ]
    );
    assert_eq!(install.list("SELECT plugin_id FROM plugin_reader_choice"), ["lamp"]);
}

#[test]
fn a_film_kept_off_the_tv_stays_off_it() {
    assert_eq!(after_closing().list("SELECT work FROM watch_off_tv"), ["film"]);
}

#[test]
fn a_restore_that_closed_something_since_says_that_it_could_read_it() {
    assert!(effects(&after_closing()).access_kept);
}

#[test]
fn a_new_server_takes_every_choice_from_the_backup() {
    let install = Install::new();
    let backup = opened(&install);
    let before = (shared(&install), consents(&install));
    let elsewhere = Install::empty();
    let brought = elsewhere.root.join(LATER);
    fs::rename(backup, &brought).unwrap();
    restore(&elsewhere, &brought);
    assert_eq!((shared(&elsewhere), consents(&elsewhere)), before);
    assert_eq!(
        elsewhere.list("SELECT id FROM automation WHERE paused=0 ORDER BY id"),
        ["a-gone", "a-off", "a-on"]
    );
    assert_eq!(
        elsewhere.list("SELECT plugin_id FROM plugin_reader_choice ORDER BY 1"),
        ["bell", "lamp"]
    );
}
