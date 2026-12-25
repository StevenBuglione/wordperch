use wordperch_address::Address;
use wordperch_address_api::address_contract;

address_contract!(Address, tempfile::tempdir().unwrap());
