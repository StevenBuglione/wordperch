use wordperch_contract::operations;
use wordperch_permissions_api::Scope;

const FOR_READERS: [&str; 28] = [
    "delete /api/v2/bookmarks/{bookmark}",
    "delete /api/v2/notes/{note}",
    "get /api/v2/authors",
    "get /api/v2/authors/{id}",
    "get /api/v2/authors/{id}/portrait",
    "get /api/v2/books",
    "get /api/v2/books/{id}",
    "get /api/v2/books/{id}/bookmarks",
    "get /api/v2/books/{id}/cover",
    "get /api/v2/books/{id}/detail",
    "get /api/v2/books/{id}/details",
    "get /api/v2/books/{id}/next-issue",
    "get /api/v2/books/{id}/notes",
    "get /api/v2/editions/{edition}/progress",
    "get /api/v2/genres",
    "get /api/v2/highlights",
    "get /api/v2/highlights/export",
    "get /api/v2/home",
    "get /api/v2/me/stats",
    "get /api/v2/notebook",
    "get /api/v2/notes/search",
    "get /api/v2/notes/{note}/revisions",
    "get /api/v2/search",
    "get /api/v2/series",
    "get /api/v2/series/{id}",
    "patch /api/v2/notes/{note}",
    "post /api/v2/books/{id}/bookmarks",
    "post /api/v2/books/{id}/notes",
];

#[test]
fn a_new_route_for_readers_keys_is_checked_against_a_keys_library_limit_first() {
    let mut opened: Vec<String> = Vec::new();
    for item in operations::paths() {
        for operation in item.operations {
            if operation.needs.scope().is_some_and(|scope| scope != Scope::Admin) {
                opened.push(format!("{} {}", operation.method.key(), item.path));
            }
        }
    }
    opened.sort();
    assert_eq!(opened, FOR_READERS);
}
