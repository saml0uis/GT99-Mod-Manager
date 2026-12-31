//! Packing many entries on `std::thread` workers. The work is every chunk of every entry; each worker takes
//! the next chunk and packs it with its own compressor. A chunk's bytes do not depend on which worker packs it, so
//! the entries are the same as one thread's.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Error;
use super::pack::{as_is, assemble, choose};
use crate::compression::zstd_err;
use crate::models::container::header::{CHUNK, Storage};

/// Every input as an entry by the 5% rule at `level`, packed on up to `threads` workers (at least one).
pub fn store_many(datas: &[&[u8]], level: i32, threads: usize) -> Result<Vec<Vec<u8>>, Error> {
    let work: Vec<(usize, usize)> = datas
        .iter()
        .enumerate()
        .flat_map(|(e, d)| (0..d.len().div_ceil(CHUNK)).map(move |c| (e, c)))
        .collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Option<Vec<u8>>>> = Mutex::new(vec![None; work.len()]);
    let failed: Mutex<Option<Error>> = Mutex::new(None);
    let workers = threads.max(1).min(work.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                let mut c = match zstd::bulk::Compressor::new(level) {
                    Ok(c) => c,
                    Err(e) => {
                        failed
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .get_or_insert(zstd_err(e));
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(e, k)) = work.get(i) else { break };
                    let d = datas[e];
                    let piece = &d[k * CHUNK..((k + 1) * CHUNK).min(d.len())];
                    match c.compress(piece) {
                        Ok(z) => done.lock().unwrap_or_else(|p| p.into_inner())[i] = Some(z),
                        Err(err) => {
                            failed
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .get_or_insert(zstd_err(err));
                            break;
                        }
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap_or_else(|p| p.into_inner()) {
        return Err(e);
    }
    let mut chunks = done.into_inner().unwrap_or_else(|p| p.into_inner()).into_iter();
    let mut out = Vec::with_capacity(datas.len());
    for d in datas {
        if d.is_empty() {
            out.push(as_is(d)?);
            continue;
        }
        let mine: Vec<Vec<u8>> = chunks
            .by_ref()
            .take(d.len().div_ceil(CHUNK))
            .map(|c| c.ok_or_else(|| Error("a chunk was not packed".into())))
            .collect::<Result<_, _>>()?;
        let lens: Vec<usize> = mine.iter().map(Vec::len).collect();
        let parts: Vec<&[u8]> = mine.iter().map(Vec::as_slice).collect();
        out.push(choose(d, assemble(Storage::Zstd, level, d.len(), &lens, &parts)?)?);
    }
    Ok(out)
}
