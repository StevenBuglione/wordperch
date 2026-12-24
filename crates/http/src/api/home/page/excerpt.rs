use wordperch_core::utf16;
use wordperch_intelligence_api::rules::plain::first_line;

pub(super) fn study_title(body: &str) -> String {
    let first = first_line(body).unwrap_or_else(|| "Study note".to_owned());
    utf16::take(&first, 80).into_owned()
}
