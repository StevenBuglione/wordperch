mod s3;
#[cfg(test)]
mod stand_in;
mod xml;

use wordperch_plugin::backup_storage::{BackupStorage, Content, Page, Receiver, StorageFailure, Upload};
use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct S3Storage;

impl Plugin for S3Storage {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl BackupStorage for S3Storage {
    fn store(&self, name: &str, content: &Content<'_>) -> Result<(), StorageFailure> {
        s3::store(name, content)
    }

    fn begin(&self, name: &str) -> Result<String, StorageFailure> {
        s3::begin(name)
    }

    fn add(&self, name: &str, upload: &str, part: u32, content: &Content<'_>) -> Result<String, StorageFailure> {
        s3::add(name, upload, part, content)
    }

    fn finish(&self, name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure> {
        s3::finish(name, upload, receipts)
    }

    fn give_up(&self, name: &str, upload: &str) -> Result<(), StorageFailure> {
        s3::give_up(name, upload)
    }

    fn unfinished(&self, prefix: &str) -> Result<Vec<Upload>, StorageFailure> {
        s3::unfinished(prefix)
    }

    fn read(&self, name: &str, offset: u64, length: u64, into: &Receiver<'_>) -> Result<(), StorageFailure> {
        s3::read(name, offset, length, into)
    }

    fn list(&self, prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure> {
        s3::list(prefix, after, limit)
    }

    fn delete(&self, name: &str) -> Result<(), StorageFailure> {
        s3::delete(name)
    }
}

wordperch_plugin::export!(S3Storage, backup_storage);

#[cfg(test)]
mod tests {
    use wordperch_plugin::backup_storage::StorageFailure;
    use wordperch_plugin::test_host::{ServiceFault, TestHost};

    use super::S3Storage;
    use super::stand_in::Bucket;

    const NAME: &str = "wordperch-backups/a/books/b";

    fn host() -> TestHost<S3Storage> {
        TestHost::new(include_str!("../plugin.json")).with_storage_service(Bucket::default())
    }

    wordperch_plugin::backup_storage_contract!(host);

    #[test]
    fn a_failure_inside_an_accepted_answer_is_a_failure() {
        let host = TestHost::<S3Storage>::new(include_str!("../plugin.json"))
            .with_storage_service(Bucket::failing_at_the_end());
        let kept = host.backups();
        let upload = kept.begin(NAME).expect("an upload");
        let receipt = kept.add(NAME, &upload, 1, b"part").expect("a receipt");
        assert_eq!(kept.finish(NAME, &upload, &[receipt]), Err(StorageFailure::Unreachable));
    }

    #[test]
    fn the_codes_services_use_are_told_in_plain_words() {
        let failed = |words: &str| StorageFailure::Failed(words.to_owned());
        for (status, code, expected) in [
            (404, "NoSuchBucket", failed("The storage has no bucket of that name.")),
            (
                400,
                "AuthorizationHeaderMalformed",
                failed("The bucket is in another region. Check the region."),
            ),
            (400, "InvalidAccessKeyId", StorageFailure::KeyRefused),
            (400, "QuotaExceeded", StorageFailure::NoSpace),
            (400, "SlowDown", StorageFailure::Busy(None)),
            (400, "RequestTimeout", StorageFailure::Unreachable),
            (404, "NoSuchKey", StorageFailure::NotFound),
            (
                400,
                "MalformedXML",
                failed("The storage refused the request (MalformedXML)."),
            ),
        ] {
            let host = host().with_service_fault(ServiceFault::Status {
                status,
                retry_after: None,
                body: code.to_owned(),
            });
            assert_eq!(host.backups().read(NAME, 0, 1), Err(expected), "{code}");
        }
        let host = host().with_service_fault(ServiceFault::Status {
            status: 404,
            retry_after: None,
            body: "NoSuchBucket".to_owned(),
        });
        assert!(
            host.backups().delete(NAME).is_err(),
            "a missing bucket is no deleted file"
        );
    }

    #[test]
    fn a_page_that_is_not_s3_is_never_an_empty_list() {
        let host = TestHost::<S3Storage>::new(include_str!("../plugin.json"))
            .with_storage_service(Bucket::another_kind_of_server());
        let kept = host.backups();
        assert!(kept.list("wordperch-backups/", None, 10).is_err());
        assert!(kept.unfinished("wordperch-backups/").is_err());
        assert!(kept.begin(NAME).is_err());
    }
}
