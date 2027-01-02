//! Prebuilt Windows manager for one pinned retail release. Only a pinned manager package can change retail.
mod compatibility;
mod content;
mod grid;
mod library;
mod measurements;
mod packages;
mod playback;
mod rims;
mod wings;
mod transaction;
mod worker;
mod yaml;
use event_pack::hex;
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const STOCK: &str = "21b71d34a7c3946bec9318a795dd2dc41867dbc88dd95f6ed786e3b9b989a599";
const INSTALLED: &str = "da07fb1e3885b6ce2d7cc4673a23c5380858280d7e209c559dcbc5108aa35d73";
const PLAYER: &str = "ea2a6445efccc196528dc7146465ccc8c8f9fcf6b71e0171b35820b425405732";
const USAGE: &str = "gt99-compat inspect GAME_DIR [EVENT.yaml|PACK.gtmod]\n\
gt99-compat install GAME_DIR FILE --allow-patch\n\
gt99-compat enable|disable GAME_DIR FILE\n\
gt99-compat restore GAME_DIR --confirm";

fn guard(path: &Path) -> Result<()> {
    for p in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        let m = match p.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err(format!("linked path {}", p.display()).into());
            }
        }
        if m.is_symlink() {
            return Err(format!("linked path {}", p.display()).into());
        }
    }
    Ok(())
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    guard(path)?;
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > limit {
        return Err(format!("invalid size or type: {}", path.display()).into());
    }
    let mut data = Vec::new();
    file.take(limit + 1).read_to_end(&mut data)?;
    if data.len() as u64 != meta.len() {
        return Err("file changed during read".into());
    }
    Ok(data)
}

fn verify(path: &Path, expected: &str) -> Result<()> {
    if hex(&read(path, 256 << 20)?) != expected {
        return Err(format!("hash mismatch: {}", path.display()).into());
    }
    Ok(())
}

fn absent(path: &Path) -> Result<()> {
    guard(path)?;
    if path.try_exists()? {
        return Err(format!("unexpected file: {}", path.display()).into());
    }
    Ok(())
}

fn identify(root: &Path) -> Result<bool> {
    Ok(fingerprint(root)? != STOCK)
}

fn fingerprint(root: &Path) -> Result<String> {
    let state = rims::state(root)?;
    fingerprint_of(root, &state)
}
fn fingerprint_of(root: &Path, state: &serde_json::Value) -> Result<String> {
    let hash = state["base"]
        .as_str()
        .ok_or("Unknown game image")?
        .to_owned();
    let patched = match hash.as_str() {
        STOCK => false,
        INSTALLED | compatibility::FIRST_PATCH | compatibility::PATCHED => true,
        _ => {
            return Err(format!(
                "unsupported game.exe {hash}. Expected stock Windows 0.9.3 or the pinned event patch. Restore other patches with their matching installer."
            ).into());
        }
    };
    let home = root.join("EVENTS/GT99LAB");
    if patched {
        verify(&home.join("game.093.original"), STOCK)
            .map_err(|_| "The verified original game.exe backup is missing or changed. Recover EVENTS/GT99LAB from this installation's backup. Do not overwrite the game.")?;
        let record = read(&home.join(format!("{hash}.installed")), 512)
            .map_err(|_| "Installation receipt missing. Restore the original EVENTS/GT99LAB folder before continuing.")?;
        if record != compatibility::receipt(&hash).as_bytes() {
            return Err(
                "Event support receipt mismatch. Recover the matching EVENTS/GT99LAB backup."
                    .into(),
            );
        }
    }
    Ok(hash)
}

fn reader_of(root: &Path, current: &str) -> Result<()> {
    let home = root.join("EVENTS/GT99LAB");
    verify(
        &home.join("Reader.exe"),
        match current {
            INSTALLED => PLAYER,
            compatibility::FIRST_PATCH => compatibility::FIRST_READER,
            compatibility::PATCHED => compatibility::READER,
            _ => return Err("Unknown game image.".into()),
        },
    )?;
    absent(&home.join("Reader.exe.config"))
}

fn installed(root: &Path) -> Result<bool> {
    let digest = fingerprint(root)?;
    let patched = digest != STOCK;
    if patched {
        reader_of(root, &digest)?
    }
    println!(
        "Windows 0.9.3 | {} | {}",
        if patched { "event patch" } else { "stock" },
        hex(&read(&root.join("game.exe"), 240 << 20)?)
    );
    Ok(patched)
}

#[cfg(windows)]
fn publish(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both UTF-16 buffers are NUL terminated and alive throughout the call.
    // MoveFileW refuses an existing destination, including a racing writer.
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn publish(_from: &Path, _to: &Path) -> Result<()> {
    Err("Windows required".into())
}

// Staging never has a JSON extension. Same-volume no-clobber publication on Windows.
fn put(path: &Path, data: &[u8]) -> Result<()> {
    guard(path)?;
    if path.try_exists()? {
        if read(path, data.len() as u64)? != data {
            return Err(format!("refusing to replace {}", path.display()).into());
        }
        return Ok(());
    }
    let temp = path.with_extension(format!("{}.part", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        if read(&temp, data.len() as u64)? != data {
            return Err("staging readback failed".into());
        }
        publish(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn sync_lock(home: &Path) -> Result<fs::File> {
    let lock = home.join("sync.lock");
    guard(&lock)?;
    let mut opts = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    Ok(opts.read(true).write(true).open(lock)?)
}

fn manage(root: &Path, export: playback::Export, bytes: &[u8], enable: bool) -> Result<()> {
    let events = root.join("EVENTS");
    let home = events.join("GT99LAB");
    let source = home.join(format!("{}.gtmod", hex(bytes)));
    let target = events.join(&export.file);
    let _lock = sync_lock(&home)?;
    guard(&target)?;
    guard(&source)?;
    let exists = target.try_exists()?;
    if exists {
        let prior = read(&target, 2_000_000)?;
        if read(&source, 256 << 10)? != bytes
            || (prior != export.data && (enable || !export.stale(&prior)?))
        {
            return Err(
                "foreign or edited output. Disable with its original archive, or move the conflicting JSON yourself"
                    .into(),
            );
        }
    }
    if enable {
        library::history(&home, &export.ledger)?;
        if !exists && source.try_exists()? && read(&source, 256 << 10)? != bytes {
            return Err("archive cache collision".into());
        }
        put(&source, bytes)?;
        put(&target, &export.data)?;
        println!(
            "Enabled {}. Launch game.exe and check EVENTS/GT99LAB/status.txt for final content and conflict checks.",
            target.display()
        );
    } else {
        if exists {
            fs::remove_file(&target)?;
        }
        println!("Disabled. Source, history, unrelated packs and saves retained.");
    }
    Ok(())
}

fn run() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    route(&args)
}
fn route(args: &[String]) -> Result<()> {
    let [action, folder, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let root = std::path::absolute(PathBuf::from(folder))?;
    if !root.is_dir()
        || root.to_string_lossy().starts_with(r"\\")
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("choose a local game folder without ..".into());
    }
    if action == "plan" {
        return packages::preflight(&root, rest);
    }
    if action == "apply" {
        packages::listen();
        return packages::apply(&root, rest);
    }
    if action == "import" && rest.len() == 1 {
        library::idle(&root)?;
        let file = std::path::absolute(&rest[0])?;
        if modfile::pack::is_pack(&file)
            && let Some(dest) = packages::import(&root, &file)?
        {
            println!("{}", dest.display());
            return Ok(());
        }
        return library::import(&root, &file);
    }
    if action == "library" && rest.is_empty() {
        return library::scan(&root);
    }
    if action == "package-measurements" && rest.len() == 1 {
        return measurements::package(&root, Path::new(&rest[0]));
    }
    if action == "verify-model" && !rest.is_empty() {
        installed(&root)?;
        let db = measurements::db()?;
        for id in rest {
            let src = db.verify(&root, id, None)?;
            println!("{id} verified {:?}", src.paints);
            if let Some(body) = db.models.get(id).and_then(|m| m.body.as_deref()) {
                let src = db.verify(&root, body, Some(id))?;
                println!("  RM {body} verified {:?}", src.paints);
            }
        }
        return Ok(());
    }
    if action == "inventory" && rest.is_empty() {
        identify(&root)?;
        return content::inventory(&root);
    }
    if action.starts_with("author-") {
        if action != "author-scan" {
            library::idle(&root)?;
        }
        identify(&root)?;
        return yaml::edit(&root, action, rest);
    }
    if action != "inspect" {
        library::idle(&root)?;
    }
    if action == "restore" && rest == ["--confirm"] {
        let state = rims::state(&root)?;
        if wings::active(&root)? {wings::change(&root,None,false)?;}
        if fingerprint_of(&root, &state)? != STOCK {
            compatibility::restore_all(&root)?;
        } else if state["active"] == true {
            rims::change(&root, "remove")?;
        }
        println!(
            "Original verified. EVENTS data stays on disk and reactivates if event support is reinstalled."
        );
        return Ok(());
    }
    let patched = installed(&root)?;
    if action == "event-support" && rest == ["--pause"] && patched {
        return compatibility::change(&root, false);
    }
    if action == "event-support" && rest == ["--allow-patch"] && !patched {
        return compatibility::change(&root, true);
    }
    match (action.as_str(), rest) {
        ("inspect", []) => return Ok(()),
        ("import", [path]) => return library::import(&root, &std::path::absolute(path)?),
        ("refine", [path, digest, id]) => {
            return yaml::refine(&root, &std::path::absolute(path)?, digest, id);
        }
        ("play", []) => return library::play(&root),
        ("install", [_, flag, _]) if flag == "--allow-patch" => (),
        ("enable" | "disable", [_, _]) => (),
        ("install", [_, flag]) if flag == "--allow-patch" => (),
        ("inspect" | "enable" | "disable", [_]) => (),
        _ => return Err(USAGE.into()),
    }
    let pack = std::path::absolute(&rest[0])?;
    guard(&pack)?;
    let digest = match (action.as_str(), rest) {
        ("install", [_, _, d]) | ("enable" | "disable", [_, d]) => Some(d),
        _ => None,
    };
    if yaml::accepts(&pack) {
        return yaml::run(&root, &pack, action, digest.map(String::as_str), patched);
    }
    if !modfile::pack::is_pack(&pack) {
        return Err("expected a .gtmod archive".into());
    }
    let (v1, faults) = modfile::pack::manifest(&pack);
    if !faults.stops() {
        println!(
            "Stock installer | {} | {} | v1 car/track manifest. Use MODS and Library > Mods > Check mod / Install mod. Base compatibility is checked there.",
            v1.name, v1.game
        );
        return if action == "inspect" {
            Ok(())
        } else {
            Err("no event patch applicable to a v1 title mod".into())
        };
    }
    let archive = read(&pack, 256 << 10)?;
    let export = playback::export(&root, &archive)?;
    if digest.is_some_and(|d| *d != export.token(&archive)) {
        return Err(
            "The package or installed content changed since preview. Refresh and review it again."
                .into(),
        );
    }
    println!("Event patch required | {}", export.summary);
    if action == "inspect" {
        return Ok(());
    }
    if !patched && action == "disable" {
        verify(&root.join("EVENTS/GT99LAB/game.093.original"), STOCK)?;
        return manage(&root, export, &archive, false);
    }
    publish_event(&root, action, patched, || {
        manage(&root, export, &archive, action != "disable")
    })
}

fn publish_event(
    root: &Path,
    action: &str,
    patched: bool,
    publish: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if action != "disable" {
        compatibility::settings(root)?;
    }
    if !patched {
        if action != "install" {
            return Err(
                "Event support absent. Use install with --allow-patch after reviewing this pack"
                    .into(),
            );
        }
        compatibility::change(&root, true)?;
    }
    let result = publish();
    // Roll back our own fresh install on a publication failure. Never uninstall
    // another pack's pre-existing Event support, even on an ID conflict or disk error.
    if !patched && let Err(error) = &result {
        if let Err(reason) = compatibility::change(&root, false) {
            return Err(format!(
                "{error}. Restore failed ({reason}). Close GT99 and run restore --confirm"
            )
            .into());
        }
        return Err(format!("{error}. Restored the previous mod selection").into());
    }
    result
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
