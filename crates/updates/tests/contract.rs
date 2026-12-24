use wordperch_updates::Updates;
use wordperch_updates_api::updates_contract;

updates_contract!(Updates, tempfile::tempdir().unwrap());
