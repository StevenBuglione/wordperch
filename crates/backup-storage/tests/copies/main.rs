#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a storage in memory that breaks its own rules fails the test"
)]

mod sending;
mod support;
mod tidying;
