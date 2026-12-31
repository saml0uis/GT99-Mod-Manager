//! Entry compression. Pure functions over bytes: nothing here touches a file. Every entry starts with
//! an entry header ([`crate::models::container::header`]); its data is zstd in independent 1 MB chunks, or the bytes
//! as they are when zstd saves less than 5%. No dictionaries. The level and chunk size are in the header.
//!
//! * [`pack`](mod@pack): one entry packed (install level 19, play level 3), the 5% rule, the entry to write;
//! * [`pool`]: many entries packed on `std::thread` workers, chunk by chunk (the same bytes as one thread);
//! * [`unpack`](mod@unpack): the header, the whole unpacked bytes, or a range reading only the chunks it touches.

pub mod pack;
pub mod pool;
pub mod unpack;

pub use pack::{as_is, pack, store, stored};
pub use pool::store_many;
pub use unpack::{header, unpack};
pub(crate) use unpack::unpack_range;

/// Bytes that do not unpack (or a value that cannot be packed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn zstd_err(e: std::io::Error) -> Error {
    Error(format!("zstd: {e}"))
}
