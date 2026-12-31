//! OVol, the content store: the on-disk layouts ([`format`](mod@format)), entry compression ([`compression`]),
//! the records and the container ([`models`]), the files on disk ([`io`]) and the insert facts the `game` volume
//! holds ([`insert`]). Reading a disc is not done here.
//!
//! What other crates use is public. The byte layouts of the container (file header, table of contents, index,
//! lock note) are built and parsed only inside this crate.

// No unsafe code in OVol: the compiler refuses it.
#![forbid(unsafe_code)]
// The derive names `::ovol::...`; this makes that path work inside the crate too.
extern crate self as ovol;

pub mod compression;
pub mod format;
pub mod insert;
pub mod io;
pub mod models;

// This is where all the magic happens :)