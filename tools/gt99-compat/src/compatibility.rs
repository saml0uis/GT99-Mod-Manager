//! One reviewed manager package. Never interpret executable edits from a
//! user-supplied mod or YAML. The stock installer only understands cars/tracks.
use super::*;
use serde::Deserialize;
pub const ARCHIVE: &str = "680752bb3c73b155f2f4830a51ee1c15388f9314b921c2e6dedb015464b6c721";
pub const READER: &str = "f21c6025419517994bfe1bd6a0853f0c7e45e4ec2973c21c4c3e3590a7f58d8c";
pub const PATCHED: &str = "c5809cd67deecc6734ea6511f76edf4ebd9979dadaba75f7b636dd8ade9c36d7";
const FIRST_ARCHIVE: &str = "edfbee16a846f0eb68096bed5012db68bfebc7844f198286f5baa5c3025a981f";
pub const FIRST_READER: &str = "27b8a9d87451a618e43850b550cd73b1d54659f30132cb07222903e802df8d6d";
pub const FIRST_PATCH: &str = "bbe85e6d3f8ad5c840e618f5d1a484aea6bbfde85f355711d810f02091f1741c";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    id: String,
    version: String,
    target: String,
    requires: String,
    capability: String,
    original: String,
    result: String,
    reader: String,
    writes: Vec<(usize, String)>,
}
pub fn receipt(hash: &str) -> String {
    if hash == INSTALLED {
        format!("GT99LAB/1 {hash}\nRC8\n")
    } else {
        let archive = if hash == FIRST_PATCH {
            FIRST_ARCHIVE
        } else {
            ARCHIVE
        };
        format!("GT99MANAGER/1 {hash}\n{archive}\n")
    }
}
pub fn build(mut stock: Vec<u8>) -> Result<Vec<u8>> {
    let file = env::current_exe()?.with_file_name("Events-0.9.3.gtmod");
    let zip = read(&file, 256 << 10)?;
    if hex(&zip) != ARCHIVE {
        return Err("Event compatibility package changed. Unpack a fresh manager.".into());
    }
    let mut files = modfile::pack::event_members(&zip)?;
    let m: Manifest = serde_json::from_slice(
        &files
            .remove("manifest.json")
            .ok_or("Missing compatibility manifest")?,
    )?;
    let extension = files.remove("hooks.bin").ok_or("Missing event support")?;
    if !files.is_empty()
        || m.format != "gt99-manager/compatibility-1"
        || m.id != "gt99.manager.events"
        || m.version != "1.1.0"
        || m.target != "windows-0.9.3"
        || m.requires != "gt2"
        || m.capability != "career.events/playback-2"
        || m.original != STOCK
        || m.result != PATCHED
        || m.reader != READER
        || hex(&stock) != STOCK
    {
        return Err("Incompatible manager package or executable".into());
    }
    for (start, bytes) in m.writes {
        if bytes.len() % 2 != 0 || !bytes.is_ascii() {
            return Err("Malformed compatibility data".into());
        }
        for i in (0..bytes.len()).step_by(2) {
            *stock
                .get_mut(start + i / 2)
                .ok_or("Invalid compatibility location")? =
                u8::from_str_radix(&bytes[i..i + 2], 16)?;
        }
    }
    stock.extend(extension);
    if hex(&stock) != PATCHED {
        return Err("Compatibility image verification failed".into());
    }
    Ok(stock)
}
fn embedded(image: &[u8]) -> Result<&[u8]> {
    // Third extension section, as in the pinned build profile.
    let number = |pos| -> Result<usize> {
        Ok(u32::from_le_bytes(
            image
                .get(pos..pos + 4)
                .ok_or("Missing section")?
                .try_into()?,
        ) as usize)
    };
    let pos = number(832 + 20)?;
    let bytes = image
        .get(pos + 4..pos + 4 + number(pos)?)
        .ok_or("Missing reader")?;
    if hex(bytes) != READER {
        return Err("Reader mismatch".into());
    }
    Ok(bytes)
}
pub fn settings(root: &Path) -> Result<()> {
    let cfg = root.join("game.cfg");
    guard(&cfg)?;
    if cfg.try_exists()? {
        for line in std::str::from_utf8(&read(&cfg, 1 << 20)?)?.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let (key, val) = (k.trim(), v.trim());
                if (key == "mixed-fields" && val != "on")
                    || (key == "debug-grid" && val != "standard")
                {
                    return Err(
                        "Set mixed-fields = on and debug-grid = standard in game.cfg before enabling events.".into(),
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn change(root: &Path, install: bool) -> Result<()> {
    transition(root, install, false)
}

pub fn restore_all(root: &Path) -> Result<()> {
    transition(root, false, true)
}

fn transition(root: &Path, install: bool, restore: bool) -> Result<()> {
    let home = root.join("EVENTS/GT99LAB");
    guard(&home)?;
    let exe = root.join("game.exe");
    let backup = home.join("game.093.original");
    let reader = home.join("Reader.exe");
    if install {
        content::career(root)?;
        settings(root)?;
        if root.as_os_str().len() > 180 {
            return Err("Use a shorter local installation path.".into());
        }
        fs::create_dir_all(&home)?;
    }
    let lock = home.join("sync.lock");
    guard(&lock)?;
    let mut opts = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    let _lock = opts
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock)?;
    let shop_lock = rims::lock_if_present(root)?;
    let current = read(&exe, 240 << 20)?;
    let state = rims::info(root, &current)?;
    let with_rims = state["active"] == true;
    if with_rims && shop_lock.is_none() {
        return Err("Missing rim manager receipt. Recover the RIMS folder.".into());
    }
    if (fingerprint_of(root, &state)? != STOCK) == install
        || hex(&read(&exe, 240 << 20)?) != hex(&current)
    {
        return Err("Game changed during review. Refresh first.".into());
    }
    if !install {
        let old = state["base"]
            .as_str()
            .ok_or("Unknown event base")?
            .to_owned();
        if !matches!(old.as_str(), INSTALLED | FIRST_PATCH | PATCHED) {
            return Err("Unrecognized executable".into());
        }
        let stock = read(&backup, 70_000_000)?;
        if hex(&stock) != STOCK {
            return Err("Damaged backup".into());
        }
        if with_rims {
            rims::switch_base(root, &current, stock, restore)?;
        } else {
            transaction::commit(root, &old, &stock)?;
        }
        // Keep unrelated or changed files, including unknown readers.
        if verify(
            &reader,
            match old.as_str() {
                INSTALLED => PLAYER,
                FIRST_PATCH => FIRST_READER,
                _ => READER,
            },
        )
        .is_ok()
        {
            if let Err(e) = fs::remove_file(reader) {
                eprintln!("Events are off. The inactive reader could not be removed: {e}");
            }
        }
        return Ok(());
    }
    let stock = if with_rims {
        read(&rims::stock_path(root), 70_000_000)?
    } else {
        current.clone()
    };
    let result = build(stock.clone())?;
    absent(&home.join("Reader.exe.config"))?;
    let history = home.join("progress-ids.txt");
    if history.try_exists()? {
        let raw = String::from_utf8(read(&history, 1_000_000)?)?;
        let mut seen = std::collections::BTreeSet::new();
        if !raw.starts_with("GT99LAB/1\n")
            || !raw.ends_with('\n')
            || raw.lines().skip(1).any(|line| {
                let mut tokens = line.split(' ');
                let (Some(id), Some(pack), Some(hash), None) =
                    (tokens.next(), tokens.next(), tokens.next(), tokens.next())
                else {
                    return true;
                };
                let valid = |s: &str, prefix: &str, max: usize| {
                    s.strip_prefix(prefix).is_some_and(|k| {
                        !k.is_empty()
                            && k.len() <= max
                            && k.bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    })
                };
                !valid(id, "gtl-event-custom-", 47)
                    || !valid(pack, "pack-", 64)
                    || !seen.insert(id)
                    || hash.len() != 64
                    || !hash
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            })
        {
            return Err(
                "Invalid progress history. Recover the original EVENTS/GT99LAB folder.".into(),
            );
        }
    } else if backup.try_exists()? {
        return Err("Missing progress history. Recover it before enabling.".into());
    } else {
        put(&history, b"GT99LAB/1\n")?
    }
    rims::ensure_stock(root, &stock)?;
    put(&reader, embedded(&result)?)?;
    put(
        &home.join(format!("{PATCHED}.installed")),
        receipt(PATCHED).as_bytes(),
    )?;
    if with_rims {
        rims::switch_base(root, &current, result, false)
    } else {
        transaction::commit(root, STOCK, &result)
    }
}
