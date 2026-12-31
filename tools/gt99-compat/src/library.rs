//! Read-only inventory for the manager. A preview is never authority to write.
use super::*;
use serde_json::{Value, json};
use std::process::Stdio;

pub fn idle(root: &Path) -> Result<()> {
    let path = root.join("game.exe");
    guard(&path)?;
    let mut opts = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    // Open without truncation. A mapped Windows image cannot be opened for writing.
    opts.write(true);
    // A freshly replaced Windows image may still be open for verification
    // by the OS. Never relax the exclusive-write check or retry indefinitely.
    for delay in [0, 75, 150, 300, 600, 1200] {
        if delay != 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
        match opts.open(&path) {
            Ok(_) => return Ok(()),
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => continue,
            Err(e) => {
                return Err(format!("Cannot access game.exe ({e}). Check the installation.").into());
            }
        }
    }
    Err("Close GT99 and check that this installation is writable.".into())
}

pub fn play(root: &Path) -> Result<()> {
    Command::new(root.join("game.exe"))
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

pub fn history(home: &Path, expected: &str) -> Result<()> {
    let ledger = String::from_utf8(read(&home.join("progress-ids.txt"), 1_000_000)?)?;
    let key = expected.split_once(' ').ok_or("empty ID")?.0;
    if !ledger.starts_with("GT99LAB/1\n")
        || ledger
            .lines()
            .any(|line| line.split_whitespace().next() == Some(key) && line != expected)
    {
        return Err(
            "Progress ID conflict or damaged history. The author must use a new event key for changed gameplay.".into(),
        );
    }
    Ok(())
}

pub fn list(dir: &Path, ext: &str) -> Result<Vec<PathBuf>> {
    guard(dir)?;
    let mut paths = Vec::new();
    if dir.try_exists()? {
        for file in fs::read_dir(dir)? {
            let path = file?.path();
            if path
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case(ext))
            {
                paths.push(path);
                if paths.len() > 128 {
                    return Err(format!(
                        "Too many .{ext} files. Keep at most 128 in {}.",
                        dir.display()
                    )
                    .into());
                }
            }
        }
    }
    paths.sort();
    Ok(paths)
}

pub fn import(root: &Path, path: &Path) -> Result<()> {
    guard(path)?;
    if yaml::accepts(path) {
        return yaml::import(root, path);
    }
    if !modfile::pack::is_pack(path) {
        return Err(
            "Choose an event YAML or a car/track .gtmod. Leave existing JSON packs in EVENTS."
                .into(),
        );
    }
    let name = path.file_name().ok_or("missing file name")?;
    if name.eq_ignore_ascii_case("Events-0.9.3.gtmod") {
        return Err("This is the bundled manager patch. Leave it in support. Choose your YAML in Events and approve the patch when enabling.".into());
    }
    let dir = root.join("MODS");
    let dest = dir.join(name);
    guard(&dest)?;
    if !dest.try_exists()? && list(&dir, "gtmod")?.len() >= 128 {
        return Err("MODS is full".into());
    }
    if modfile::pack::has_json_manifest(path)? {
        return Err("Unsupported or ambiguous package. Keep compatibility files in support.".into());
    }
    let (_, faults) = modfile::pack::manifest(path);
    if faults.stops() {
        return Err(format!("Mods accepts native car and track packages. Add new events as YAML. Keep earlier event archives in MODS to preserve progress.\n{}", faults.check_txt()).into());
    }
    let bytes = read(path, 256 << 20)?;
    let (_, check) = modfile::pack::parse(&bytes);
    if check.stops() {
        return Err(check.check_txt().into());
    }
    fs::create_dir_all(dir)?;
    put(&dest, &bytes)
}

fn package(root: &Path, path: &Path, row: &mut Value) -> Result<()> {
    guard(path)?;
    let (v1, faults) = modfile::pack::manifest(path);
    if !faults.stops() {
        if modfile::pack::has_json_manifest(path)? {
            return Err("Both native and JSON manifests found.".into());
        }
        *row = json!({"kind":"stock","name":v1.name,"version":"1","required":v1.game.to_uppercase(),
            "title":"Car / track package","description":"Install or remove this package in GT99 → Library → Mods.",
            "info":"Select this file under Mod file. Choose Check mod, then Install mod. The game checks the base and manages removal."});
        return Ok(());
    }
    let data = read(path, 256 << 10)?;
    let out = playback::export(root, &data)?;
    let entries = modfile::pack::event_members(&data)?;
    let meta: Value =
        serde_json::from_slice(entries.get("manifest.json").ok_or("missing manifest")?)?;
    let events = root.join("EVENTS");
    let home = events.join("GT99LAB");
    let target = events.join(&out.file);
    let digest = hex(&data);
    let source = home.join(format!("{digest}.gtmod"));
    guard(&target)?;
    guard(&source)?;
    *row = out.preview.clone();
    row["archive"] = json!(true);
    row["version"] = meta["version"].clone();
    row["author"] = meta["author"].clone();
    row["digest"] = json!(out.token(&data));
    let staged = target.try_exists()?;
    if staged {
        let prior = read(&target, 2_000_000)?;
        let stale = out.stale(&prior)?;
        row["stale"] = json!(stale);
        if (prior != out.data && !stale)
            || !source.try_exists()?
            || read(&source, 256 << 10)? != data
        {
            return Err(
                "A different version or edited event uses this file. Disable with the original package first.".into(),
            );
        }
    } else if home.join("progress-ids.txt").try_exists()? {
        history(&home, &out.ledger)?;
    }
    row["staged"] = json!(staged);
    row["kind"] = json!("event");
    row["output"] = json!(out.file);
    Ok(())
}

pub fn scan(root: &Path) -> Result<()> {
    let image = read(&root.join("game.exe"), 240 << 20)?;
    if rims::needs_import(root,&image)? {
        // Import-only state. No operation is allowed to trust an unverified image.
        println!("{}",json!({"recoverPackage":true,"issue":"Import the separate GT Auto Rims .gtmod in Mods to verify the existing installation.","titles":[],"packs":[],"version":"Package required","digest":hex(&image)}));
        return Ok(());
    }
    let shop = rims::info(root, &image)?;
    let digest = fingerprint_of(root, &shop)?;
    let patched = digest != STOCK;
    let version = match digest.as_str() {
        INSTALLED => "GT99LAB RC8/9",
        compatibility::FIRST_PATCH => "Events 1.0",
        compatibility::PATCHED => "Events 1.1",
        _ => "Original game",
    };
    let repair = patched && reader_of(root, &digest).is_err();
    let mut titles = Vec::new();
    for id in ["gt1", "gt2", "gt3", "gt4"] {
        let path = root.join(format!("content/{id}/{id}/index.ovi"));
        if guard(&path).is_ok() && path.is_file() {
            titles.push(id.to_uppercase())
        }
    }
    let events = root.join("EVENTS");
    let mut rows = Vec::new();
    let files = list(&events, "json")?;
    let status_path = events.join("GT99LAB/status.txt");
    let status = read(&status_path, 128000)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    let configured = packages::rows(root, &shop, patched, &mut rows)?;
    yaml::scan(root, &mut rows)?;
    for path in list(&root.join("MODS"), "gtmod")? {
        let mut row = json!({});
        if let Err(reason) = package(root, &path, &mut row) {
            row["kind"] = json!("blocked");
            row["reason"] = json!(reason.to_string());
        }
        row["path"] = json!(path);
        rows.push(row);
    }
    for path in &files {
        let name = path
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or("non-Unicode file name")?;
        if !rows
            .iter()
            .any(|r| r["output"].as_str() == Some(name) && r["staged"] == true)
        {
            rows.push(json!({"kind":"legacy","name":name,"path":path,"output":name,
                "title":"External event file","description":"Managed outside this app. GT99 checks it on game launch.",
                "info":"To turn it off, close GT99 and move this JSON outside EVENTS. This manager leaves it untouched."}));
        }
    }
    for row in &mut rows {
        if let Some(name) = row["output"].as_str() {
            if let Some(line) = status.lines().find(|s| {
                ["ACTIVE  ", "SKIP    "]
                    .iter()
                    .any(|prefix| s.starts_with(&format!("{prefix}{name}    ")))
            }) {
                row["report"] = json!(line);
            }
        }
    }
    println!(
        "{}",
        json!({"modified":configured||patched||shop["active"]==true,"patched":patched,"digest":hex(&image),"version":version,"earlier":matches!(digest.as_str(), INSTALLED | compatibility::FIRST_PATCH),"repair":repair,"titles":titles,"packs":rows,"jsonCount":files.len(),
        "issue":Value::Null})
    );
    Ok(())
}
