//! The in-memory library passes the library contract (Kotlin `InMemoryLibraryProviderTest`): with every optional
//! capability, with none (every optional operation then fails as unsupported) and with IDs that are text (#90).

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
