use std::io::{Seek as _, SeekFrom};

use super::elsewhere::Bucket;
use super::*;

const MIB: u64 = 1024 * 1024;
const BOOKS: [u64; 3] = [400 * MIB, 380 * MIB, 300 * MIB];
const MORE_MEMORY: u64 = 160 * MIB;
const SLOWEST_USUAL_ANSWER: Duration = Duration::from_millis(250);

impl Server {
    fn add_large_book(&self, id: &str, size: u64) {
        let originals = self.root.join("assets/originals");
        fs::create_dir_all(&originals).unwrap();
        let path = originals.join(id);
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(id.as_bytes()).unwrap();
        file.seek(SeekFrom::Start(size - 1)).unwrap();
        file.write_all(b"x").unwrap();
        let digest = snapshot::file_digest(&path).unwrap();
        fs::rename(&path, originals.join(format!("{digest}.epub"))).unwrap();
        self.sql(&format!(
            "INSERT INTO library_series(id) VALUES('series-{id}');
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
               VALUES('{id}','series-{id}','{digest}','wp-epub-text-1');"
        ));
    }

    fn memory(&self, name: &str) -> u64 {
        let status = fs::read_to_string(self.proc("status")).unwrap();
        let line = status.lines().find_map(|line| line.strip_prefix(name)).unwrap();
        let kib: u64 = line.trim_matches([':', '\t', ' ', 'k', 'B']).parse().unwrap();
        kib * 1024
    }

    fn proc(&self, file: &str) -> PathBuf {
        let id = self.process.as_ref().unwrap().id();
        PathBuf::from(format!("/proc/{id}/{file}"))
    }

    fn forget_the_peak(&self) {
        fs::write(self.proc("clear_refs"), "5").unwrap();
    }

    fn answers(&self, waits: &mut Vec<Duration>) {
        let reader = format!("wordperch-reader={READER}");
        let asked = Instant::now();
        assert_eq!(self.ask("GET", "jobs", Some(&reader), None).status, 200);
        waits.push(asked.elapsed());
    }
}

fn usual(waits: &mut [Duration]) -> Duration {
    waits.sort_unstable();
    waits[waits.len() / 2]
}

#[test]
fn a_backup_over_a_gigabyte_is_copied_and_brought_back_in_little_memory() {
    let bucket = Bucket::new();
    let mut old = Server::claimed();
    let key = old.copies_to(&bucket.details());
    old.until_copied(1);
    for (id, size) in ["one", "two", "three"].into_iter().zip(BOOKS) {
        old.add_large_book(id, size);
    }
    let small = old.newest("nightly");
    old.copy_now();
    old.until("the large backup is made", || old.newest("nightly") != small);
    old.everyone_is_signed_in();
    let (mut idle, mut busy) = (Vec::new(), Vec::new());
    for _ in 0..50 {
        old.answers(&mut idle);
    }
    let resting = old.memory("VmRSS");
    old.forget_the_peak();
    let begun = Instant::now();
    let mut told = Instant::now();
    old.until("the large copy is sent", || {
        old.answers(&mut busy);
        let storage = old.storage();
        if told.elapsed() > Duration::from_secs(3) {
            told = Instant::now();
            println!("{:?} {}", begun.elapsed(), storage["sending"]);
        }
        storage["last"]["number"] == 2
    });
    let copied = begun.elapsed();
    let more = old.memory("VmHWM").saturating_sub(resting);
    let (idle, busy) = (usual(&mut idle), usual(&mut busy));
    println!(
        "sent in {copied:?} with {} MiB more; answers {idle:?} at rest, {busy:?} while sending",
        more / MIB
    );
    assert!(old.storage()["last"]["bytes"].as_u64() > Some(1024 * MIB));
    assert!(more < MORE_MEMORY, "sending took {} MiB more", more / MIB);
    assert!(busy < SLOWEST_USUAL_ANSWER, "readers waited {busy:?}");
    old.stop();

    let new = Server::empty();
    let search = json!({"storage": bucket.details(), "recoveryKey": key});
    let mut chosen = search.clone();
    chosen["copy"] = new.told("POST", "/find", &search).body["copies"][0]["copy"].clone();
    let resting = new.memory("VmRSS");
    new.forget_the_peak();
    let begun = Instant::now();
    assert_eq!(new.told("POST", "/restore", &chosen).status, 202);
    assert_eq!(new.fetched(), Value::Null);
    let more = new.memory("VmHWM").saturating_sub(resting);
    println!("brought back in {:?} with {} MiB more", begun.elapsed(), more / MIB);
    assert!(more < MORE_MEMORY, "fetching took {} MiB more", more / MIB);
    assert_eq!(new.restored()["state"], "done");
}
