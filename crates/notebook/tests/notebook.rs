#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failed step fails the test"
)]

#[path = "notebook/archives.rs"]
mod archives;
#[path = "notebook/bench.rs"]
mod bench;
#[path = "notebook/changes.rs"]
mod changes;
#[path = "notebook/diary.rs"]
mod diary;
#[path = "notebook/forgetting.rs"]
mod forgetting;
#[path = "notebook/journals.rs"]
mod journals;
#[path = "notebook/markdown.rs"]
mod markdown;
#[path = "notebook/measuring.rs"]
mod measuring;
#[path = "notebook/pairs.rs"]
mod pairs;
#[path = "notebook/places.rs"]
mod places;
#[path = "notebook/quiet.rs"]
mod quiet;
#[path = "notebook/random.rs"]
mod random;
#[path = "notebook/reading.rs"]
mod reading;
#[path = "notebook/recalling.rs"]
mod recalling;
#[path = "notebook/replaying.rs"]
mod replaying;
#[path = "notebook/tidying.rs"]
mod tidying;
#[path = "notebook/undoing.rs"]
mod undoing;
#[path = "notebook/way.rs"]
mod way;
#[path = "notebook/whole.rs"]
mod whole;
#[path = "notebook/wording.rs"]
mod wording;
#[path = "notebook/writing.rs"]
mod writing;
