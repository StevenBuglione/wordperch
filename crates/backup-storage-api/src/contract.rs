#![expect(clippy::expect_used, reason = "contract tests fail by panicking")]

mod choices;

use bytes::Bytes;

use crate::{FOLDER, Failure, Storage, Upload};

pub use choices::{
    a_changed_key_keeps_the_copies_and_another_bucket_starts_over,
    a_new_recovery_key_replaces_the_old_one_once_it_is_confirmed,
    a_restore_without_storage_says_so_until_it_is_set_up_again, nothing_is_copied_until_the_recovery_key_is_confirmed,
};

fn named(name: &str) -> String {
    format!("{FOLDER}contract/{name}")
}

fn size(length: usize) -> u64 {
    u64::try_from(length).expect("a size")
}

async fn names(storage: &dyn Storage, prefix: &str, limit: u32) -> Vec<String> {
    let (mut found, mut after) = (Vec::new(), None::<String>);
    for _ in 0..100 {
        let page = storage.list(prefix, after.as_deref(), limit).await.expect("a page");
        assert!(page.files.len() <= usize::try_from(limit).expect("a size"));
        found.extend(page.files.into_iter().map(|file| file.name));
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    assert_eq!(after, None, "a list ends");
    found.sort();
    found
}

pub async fn a_file_comes_back_as_it_was_sent(storage: &dyn Storage) {
    let name = named("whole/file");
    let bytes: Vec<u8> = (0..=250_u8).cycle().take(300_000).collect();
    storage
        .store(&name, Bytes::from_static(b"older"))
        .await
        .expect("stored");
    storage.store(&name, bytes.clone().into()).await.expect("replaced");
    for (offset, length) in [(0_usize, 300_000_usize), (0, 44), (299_990, 10), (100_000, 65_552)] {
        let read = storage
            .read(&name, size(offset), size(length))
            .await
            .expect("a part of it");
        assert_eq!(
            Some(&read[..]),
            bytes.get(offset..offset + length),
            "{length} from {offset}"
        );
    }
    let page = storage.list(&name, None, 10).await.expect("a page");
    let sizes: Vec<u64> = page.files.iter().map(|file| file.size).collect();
    assert_eq!(sizes, [300_000]);
}

pub async fn a_list_has_every_file_under_a_name_and_no_other(storage: &dyn Storage) {
    let mut sent: Vec<String> = (0..7).map(|at| named(&format!("many/{at}"))).collect();
    for name in &sent {
        storage.store(name, Bytes::from_static(b"x")).await.expect("stored");
    }
    let near = named("many-more/1");
    storage.store(&near, Bytes::from_static(b"x")).await.expect("stored");
    sent.sort();
    for limit in [1, 3, 100] {
        assert_eq!(names(storage, &named("many/"), limit).await, sent);
    }
    assert_eq!(names(storage, &named("nothing/"), 10).await, Vec::<String>::new());
}

pub async fn parts_become_a_file_only_when_finished(storage: &dyn Storage, part: usize) {
    let name = named("parts/file");
    let upload = Upload {
        id: storage.begin(&name).await.expect("begun"),
        name: name.clone(),
    };
    let (first, last) = (Bytes::from(vec![1_u8; part]), Bytes::from_static(b"the end"));
    let cut = Bytes::from(vec![9_u8; part]);
    storage.add(&upload, 1, cut).await.expect("a part");
    let receipts = [
        storage.add(&upload, 1, first.clone()).await.expect("the part again"),
        storage.add(&upload, 2, last.clone()).await.expect("the last part"),
    ];
    assert_eq!(names(storage, &named("parts/"), 10).await, Vec::<String>::new());
    assert_eq!(storage.read(&name, 0, 10).await, Err(Failure::NotFound));
    let open = storage.unfinished(&named("parts/")).await.expect("uploads");
    assert!(open.is_empty() || open == [upload.clone()], "{open:?}");
    storage.finish(&upload, &receipts).await.expect("finished");
    let size = size(first.len());
    let whole = [first, last].concat();
    assert_eq!(storage.read(&name, 0, size + 7).await.expect("the file"), whole);
    assert_eq!(
        storage.read(&name, size, 7).await.expect("its end"),
        b"the end".as_slice()
    );
}

pub async fn giving_up_leaves_nothing_and_keeps_finished_files(storage: &dyn Storage) {
    let name = named("given-up/file");
    storage
        .store(&name, Bytes::from_static(b"finished"))
        .await
        .expect("stored");
    let upload = Upload {
        id: storage.begin(&name).await.expect("begun"),
        name: name.clone(),
    };
    let receipt = storage
        .add(&upload, 1, Bytes::from_static(b"part"))
        .await
        .expect("a part");
    storage.give_up(&upload).await.expect("given up");
    storage.give_up(&upload).await.expect("given up already");
    assert!(storage.finish(&upload, &[receipt]).await.is_err());
    let open = storage.unfinished(&named("given-up/")).await.expect("uploads");
    assert_eq!(open, []);
    assert_eq!(storage.read(&name, 0, 8).await.expect("the file"), "finished");
}

pub async fn deleting_takes_one_file_and_is_fine_twice(storage: &dyn Storage) {
    let (one, other) = (named("gone/a"), named("gone/a-other"));
    for name in [&one, &other] {
        storage.store(name, Bytes::from_static(b"x")).await.expect("stored");
    }
    storage.delete(&one).await.expect("deleted");
    storage.delete(&one).await.expect("deleted already");
    assert_eq!(storage.read(&one, 0, 1).await, Err(Failure::NotFound));
    assert_eq!(names(storage, &named("gone/"), 10).await, [other]);
}

pub async fn names_outside_the_folder_are_refused(storage: &dyn Storage) {
    for name in ["holiday/photo.jpg", "wordperch-backups", "wordperch-backups/../x", ""] {
        let bytes = Bytes::from_static(b"x");
        assert!(storage.store(name, bytes).await.is_err(), "{name}");
        assert!(storage.read(name, 0, 1).await.is_err(), "{name}");
        assert!(storage.delete(name).await.is_err(), "{name}");
        assert!(storage.begin(name).await.is_err(), "{name}");
    }
    assert!(storage.list("", None, 10).await.is_err());
}

pub async fn every_rule(storage: &dyn Storage, part: usize) {
    a_file_comes_back_as_it_was_sent(storage).await;
    a_list_has_every_file_under_a_name_and_no_other(storage).await;
    parts_become_a_file_only_when_finished(storage, part).await;
    giving_up_leaves_nothing_and_keeps_finished_files(storage).await;
    deleting_takes_one_file_and_is_fine_twice(storage).await;
    names_outside_the_folder_are_refused(storage).await;
}

#[macro_export]
macro_rules! backup_storage_choices_contract {
    ($db:ty, $choices:ty, $fresh:expr) => {
        #[test]
        fn a_restore_without_storage_says_so_until_it_is_set_up_again() {
            $crate::contract::a_restore_without_storage_says_so_until_it_is_set_up_again::<$db, $choices>(&$fresh);
        }

        #[test]
        fn nothing_is_copied_until_the_recovery_key_is_confirmed() {
            $crate::contract::nothing_is_copied_until_the_recovery_key_is_confirmed::<$db, $choices>(&$fresh);
        }

        #[test]
        fn a_changed_key_keeps_the_copies_and_another_bucket_starts_over() {
            $crate::contract::a_changed_key_keeps_the_copies_and_another_bucket_starts_over::<$db, $choices>(&$fresh);
        }

        #[test]
        fn a_new_recovery_key_replaces_the_old_one_once_it_is_confirmed() {
            $crate::contract::a_new_recovery_key_replaces_the_old_one_once_it_is_confirmed::<$db, $choices>(&$fresh);
        }
    };
}
