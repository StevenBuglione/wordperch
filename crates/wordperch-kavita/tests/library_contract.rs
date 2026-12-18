//! Kavita passes the library provider contract (Kotlin `KavitaLibraryProviderTest`) against a stand-in Kavita on
//! loopback serving the contract's library through Kavita's own API.
#![allow(clippy::expect_used, reason = "tests fail by panicking")]

use wordperch_kavita::{Kavita, KavitaLibraryProvider};
use wordperch_testkit::library::{ContractIds, FakeKavita, Subject};

wordperch_testkit::library_contract!(ContractIds::Numbers, async {
    let kavita = FakeKavita::start();
    let client = Kavita::new(&kavita.base(), None).expect("a client");
    Subject::new(KavitaLibraryProvider::new(client)).keeping(kavita)
});
