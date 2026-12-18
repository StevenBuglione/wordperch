//! The library provider contract kit (#269, Kotlin `plugins/testing/library-contract`): the synthetic library every
//! provider is tested against ([`data`]), the 19 checks every provider passes ([`contract`], run with
//! [`crate::library_contract!`]), and what serves the library to a provider under test: a stand-in Kavita on loopback
//! ([`FakeKavita`]), the library service a WebAssembly provider asks ([`ContractUpstream`]) and a provider that holds
//! it in memory ([`InMemoryLibraryProvider`]). Everything is synthetic; nothing reaches a real library.

pub mod contract;
pub mod data;
mod kavita;
mod memory;
mod upstream;

pub use contract::Subject;
pub use data::ContractIds;
pub use kavita::FakeKavita;
pub use memory::{ALL, InMemoryLibraryProvider};
pub use upstream::{ContractUpstream, Refusal};
