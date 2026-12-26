use wordperch_library_provider_api::AgeLimit;
use wordperch_video_api::Ages;

use super::super::ages;

const fn limit(rating: i32, include_unrated: bool) -> AgeLimit {
    AgeLimit {
        rating,
        include_unrated,
    }
}

#[test]
fn a_shared_screen_and_a_readers_limit_both_count() {
    let below = |below, unknown| Some(Ages { below, unknown });
    assert_eq!(ages(None, false), None);
    assert_eq!(ages(None, true), below(18, true));
    assert_eq!(ages(Some(limit(8, false)), false), below(14, false));
    assert_eq!(ages(Some(limit(8, true)), true), below(14, true));
    assert_eq!(ages(Some(limit(14, true)), true), below(18, true));
    assert_eq!(ages(Some(limit(0, false)), true), below(1, false));
}
