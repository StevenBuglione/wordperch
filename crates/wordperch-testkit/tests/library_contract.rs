use wordperch_testkit::library::{ALL, ContractIds, InMemoryLibraryProvider, Subject};

mod full {
    use super::*;
    wordperch_testkit::library_contract!(ContractIds::Numbers, async {
        Subject::new(InMemoryLibraryProvider::new(&ALL, ContractIds::Numbers))
    });
}

mod minimal {
    use super::*;
    wordperch_testkit::library_contract!(ContractIds::Numbers, async {
        Subject::new(InMemoryLibraryProvider::new(&[], ContractIds::Numbers))
    });
}

mod text_ids {
    use super::*;
    wordperch_testkit::library_contract!(ContractIds::Text, async {
        Subject::new(InMemoryLibraryProvider::new(&ALL, ContractIds::Text))
    });
}
