mod common;

use wordperch_testkit::library::{ContractIds, FakeKavita, Subject};

wordperch_testkit::library_contract!(ContractIds::Numbers, async {
    let kavita = FakeKavita::start().expect("a synthetic Kavita server");
    let lab = common::Lab::new(|_| {});
    let provider = lab
        .host
        .open_bundled(&kavita.base(), None)
        .await
        .expect("the included component");
    Subject::new(provider).keeping(kavita)
});
