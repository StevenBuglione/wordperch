mod server;
#[cfg(test)]
mod stand_in;

use wordperch_plugin::backup_storage::{BackupStorage, Content, Page, Receiver, StorageFailure, Upload};
use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct HelloStorage;

impl Plugin for HelloStorage {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl BackupStorage for HelloStorage {
    fn store(&self, name: &str, content: &Content<'_>) -> Result<(), StorageFailure> {
        server::store(name, content)
    }

    fn begin(&self, name: &str) -> Result<String, StorageFailure> {
        server::begin(name)
    }

    fn add(&self, name: &str, upload: &str, part: u32, content: &Content<'_>) -> Result<String, StorageFailure> {
        server::add(name, upload, part, content)
    }

    fn finish(&self, name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure> {
        server::finish(name, upload, receipts)
    }

    fn give_up(&self, name: &str, upload: &str) -> Result<(), StorageFailure> {
        server::give_up(name, upload)
    }

    fn unfinished(&self, prefix: &str) -> Result<Vec<Upload>, StorageFailure> {
        server::unfinished(prefix)
    }

    fn read(&self, name: &str, offset: u64, length: u64, into: &Receiver<'_>) -> Result<(), StorageFailure> {
        server::read(name, offset, length, into)
    }

    fn list(&self, prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure> {
        server::list(prefix, after, limit)
    }

    fn delete(&self, name: &str) -> Result<(), StorageFailure> {
        server::delete(name)
    }
}

wordperch_plugin::export!(HelloStorage, backup_storage);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;

    use super::HelloStorage;
    use super::stand_in::FileServer;

    fn host() -> TestHost<HelloStorage> {
        TestHost::new(include_str!("../plugin.json")).with_storage_service(FileServer::default())
    }

    wordperch_plugin::backup_storage_contract!(host);
}
