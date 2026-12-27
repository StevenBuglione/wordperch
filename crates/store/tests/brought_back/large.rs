use std::fs;

use rusqlite::Connection;
use wordperch_store::DATABASE_FILE;

use super::{Trip, Written, newest, open};

const BOOKS: u32 = 6_000;
const NOTES: u32 = 20_000;

fn fill(db: &Connection) {
    db.execute_batch(&format!(
        "CREATE TEMP TABLE n AS WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM c WHERE i<{NOTES}) SELECT i FROM c;
         INSERT INTO library_series(id) SELECT 'large-'||i FROM n WHERE i<={BOOKS};
         INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
             SELECT 'large-'||i,'large-'||i,'kavita','large-'||i,'0','origin',1700000000 FROM n WHERE i<={BOOKS};
         INSERT INTO reading_edition SELECT 'large-e-'||i,'large-'||i,printf('%064d',i),'epub-text-v1' FROM n WHERE i<={BOOKS};
         INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
             SELECT 'large-n-'||i,'alice','large-'||(i%{BOOKS}+1),'large-e-'||(i%{BOOKS}+1),'c1.xhtml',i,i+40,
                 'A sentence that somebody marked while reading.','What it made them think of, in a line or two.',1,1700000000+i,1700000000+i FROM n;"
    ))
    .unwrap();
}

#[test]
#[ignore = "takes long: run it to measure how long a large library needs"]
fn a_large_library_goes_back() {
    for (changed, what) in [("i%40=0", "500 notes"), ("1", "every note")] {
        let trip = Trip::filled(newest(), Written::Everything, fill).upgraded();
        open(&trip.at("live"))
            .execute_batch(&format!(
                "CREATE TEMP TABLE n AS WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM c WHERE i<{NOTES}) SELECT i FROM c;
                 UPDATE reader_note SET body='Thought about again.', revision=revision+1, updated_at=1800000000
                     WHERE id IN (SELECT 'large-n-'||i FROM n WHERE {changed})"
            ))
            .unwrap();
        let size = fs::metadata(trip.at("live").join(DATABASE_FILE)).unwrap().len() / 1_000_000;
        let started = std::time::Instant::now();
        let brought = trip.back().writes.unwrap();
        let took = started.elapsed();
        assert_eq!((brought.brought, brought.left_out), (brought.written, vec![]));
        println!(
            "{BOOKS} books, {NOTES} notes, {size} MB, {what} changed: {took:.1?} for {}",
            brought.written
        );
    }
}
