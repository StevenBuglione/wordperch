mod common;

use wordperch_plugins_api::host::KAVITA;
use wordperch_testkit::library::{ContractIds, FakeKavita, Subject};

wordperch_testkit::library_contract!(ContractIds::Numbers, async {
    let kavita = FakeKavita::start().expect("a synthetic Kavita server");
    let lab = common::Lab::new(|_| {});
    lab.stock("kavita/wordperch-kavita.wasm").await;
    let provider = lab
        .host
        .open_provider(KAVITA, &kavita.base(), None)
        .await
        .expect("the installed plugin");
    Subject::new(provider).keeping((kavita, lab))
});
