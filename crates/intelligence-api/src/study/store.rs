use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_library_api::notes;

#[derive(Debug, Clone, Copy)]
pub struct Kept<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub edition: &'a str,
}
