mod chats;
mod memory;
mod places;

pub use chats::{brief, list_chats, name_sources, read_chat, search_chats};
pub use memory::{correct, forget, forget_all, forget_asked, kept_out, remember, shelf, space_of};
pub use places::{
    book_of_chat, chat_books, copy_places, fence, furthest, place_new, places, put_places, raise, retitled, unplaced,
};

use wordperch_intelligence_api::spaces::Space;

const VISIBLE: &str = "EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='message' AND p.subject_id=m.id
    AND p.edition_id=:edition AND (p.section,p.utf16_offset)<=(:section,:offset))";
const SAID: &str = "m.kept_out=0 AND (m.role='reader' OR m.scope IS NOT NULL)";
const TITLED: &str = "EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='title' AND p.subject_id=t.id
    AND p.edition_id=:edition AND (p.section,p.utf16_offset)<=(:section,:offset))";

const fn book_of(space: &Space) -> &String {
    match space {
        Space::Book(book) => book,
    }
}
