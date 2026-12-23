use bytes::Bytes;
use wordperch_backup_storage_api::{FOLDER, Failure, Problem, Storage};

use super::new_id;
use super::patient::{Pace, Patient};

pub async fn check(storage: &dyn Storage) -> Result<(), Problem> {
    let id = new_id().ok_or(Problem::Failed)?;
    let name = format!("{FOLDER}check-{id}");
    let bytes = Bytes::from(format!(
        "WordPerch wrote this to see whether it can keep backups here: {id}"
    ));
    let size = u64::try_from(bytes.len()).map_err(|_| Problem::Failed)?;
    let asked = Patient::new(storage, Pace::QUICK);
    asked.store(&name, bytes.clone()).await?;
    let read = asked.read(&name, 0, size).await;
    let listed = asked.all(&name).await;
    asked.delete(&name).await?;
    if read? != bytes || !listed?.iter().any(|file| file.name == name && file.size == size) {
        return Err(Problem::Changed);
    }
    match storage.read(&name, 0, size).await {
        Err(Failure::NotFound) => Ok(()),
        Ok(_) => Err(Problem::KeyRefused),
        Err(failure) => Err(Problem::from(&failure)),
    }
}
