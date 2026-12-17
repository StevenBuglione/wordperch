//! Book formats: EPUB, KEPUB, FB2, PDF, CBZ, CB7, CBR and fonts. Synchronous and storage-free.
//!
//! Milestone M6 ports the Kotlin server's format code here (#266). Text the Kotlin server stored must come out the
//! same, byte for byte, so this crate starts with the JVM behaviour that text depends on ([`java`]), the way
//! `java.util.zip.ZipFile` reads archives ([`zip`]), a comic's page order ([`order`]) and the reading blocks
//! ([`blocks`]). [`epub`] reads EPUB books, on [`html`] (jsoup's model over html5ever) and [`xml`] (Xerces's
//! decoding over roxmltree, in every charset Java decodes that a book is likely to name); [`ebooks`] converts KEPUB
//! and FB2 books to the EPUB [`epub`] then reads, and refuses Kindle books; [`comic`] reads CBZ, CB7 and CBR comics.
//! Native libraries (pdfium for PDFs, unRAR for CBR comics) never run in the server: [`helper`] is the protocol and
//! the launcher for the separate `wordperch-content-helper` program that does one such job at a time.
//!
//! Everything is checked against vectors the Kotlin server writes (`tests/fixtures/formats/`, written by
//! `FormatVectorsTest`); see `tests/vectors.rs`.

pub mod blocks;
pub mod comic;
pub mod ebooks;
pub mod epub;
pub mod fonts;
pub mod helper;
pub mod html;
pub mod java;
pub mod order;
pub mod pdf;
pub mod xml;
pub mod zip;

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;
