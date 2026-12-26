use wordperch_accounts_api::permissions::Permissions;
use wordperch_core::db::Db;
use wordperch_library_api::bookmarks::Bookmarks;
use wordperch_library_api::catalog::Catalog;
use wordperch_library_api::events::Events;
use wordperch_library_api::loans::Loans;
use wordperch_library_api::notes::Notes;
use wordperch_reading_api::account::Account;
use wordperch_reading_api::evidence::Evidence;
use wordperch_reading_api::position::Position;
use wordperch_reading_api::printed::Printed;

pub trait Config<D: Db> {
    type Permissions: Permissions<D>;
    type Bookmarks: Bookmarks<D>;
    type Catalog: Catalog<D>;
    type Notes: Notes<D>;
    type Loans: Loans<D>;
    type Events: Events<D>;
    type Account: Account<D>;
    type Evidence: Evidence<D>;
    type Position: Position<D>;
    type Printed: Printed<D>;
}
