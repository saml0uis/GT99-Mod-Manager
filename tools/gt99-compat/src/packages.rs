//! Declarative packages. A descriptor never selects a program, a path or executable bytes.
use super::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Need {
    capability: String,
    reason: String,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Action {
    Initialize { resource: String, mode: String },
    Refresh { resource: String, when: String },
    Settings { schema: String },
}
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Descriptor {
    format: String,
    id: String,
    version: String,
    kind: String,
    category: String,
    manager_api: u32,
    name: String,
    description: String,
    #[serde(default)]
    usage: Option<String>,
    target: String,
    recipe: String,
    provides: Vec<String>,
    requires: Vec<Need>,
    conflicts: Vec<Need>,
    actions: Vec<Action>,
}

const WHEEL: &str = "wheel-shop/3";
const TEXT: &str = "menu-text/1";
fn simple(s: &str, limit: usize) -> bool {
    !s.is_empty()
        && s.len() <= limit
        && !s.chars().any(|c| {
            c.is_control() || matches!(c,'<'|'>'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
}
fn parse(raw: &[u8], reviewed: bool) -> Result<Descriptor> {
    let d: Descriptor = serde_json::from_slice(raw)?;
    if d.format != "gt99-manager/package-1"
        || d.manager_api != 1
        || d.target != "windows-0.9.3"
        || d.category != "cosmetic"
        || !simple(&d.name, 52)
        || !simple(&d.description, 160)
        || d.usage.as_ref().is_some_and(|v| !simple(v,140))
        || !simple(&d.version, 40)
        || !simple(&d.id, 64)
        || !d
            .id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b))
        || d.id.starts_with('.')
        || d.id.ends_with('.')
        || d.id.contains("..")
        || d.id.find('.').is_none()
        || d.requires
            .iter()
            .chain(&d.conflicts)
            .any(|n| !simple(&n.reason, 150) || !simple(&n.capability, 80))
    {
        return Err("Unsupported package schema, identity or target.".into());
    }
    match d.recipe.as_str() {
        r if reviewed && d.kind=="managed-logic" && wings::provider(r).is_some_and(|p|
            d.id==p.id && d.provides==[p.capability])=>{}
        WHEEL if reviewed && d.kind == "managed-logic" && d.id == "gt99.manager.rims" => {}
        TEXT if d.kind == "managed-data"
            && d.provides == ["menu.text/1"]
            && !d.id.starts_with("gt99.") => {}
        _ => {
            return Err(
                "Unknown or untrusted recipe. Logic requires a reviewed manager profile.".into(),
            );
        }
    }
    let mut keys = BTreeSet::new();
    for a in &d.actions {
        let key = match a {
            Action::Initialize { resource, mode }
                if d.recipe == WHEEL && resource == "designs" && mode == "on-enable" =>
            {
                "initialize"
            }
            Action::Refresh { resource, when }
                if d.recipe == WHEEL && resource == "designs" && when == "stale" =>
            {
                "refresh"
            }
            Action::Settings { schema } if d.recipe == TEXT && schema == "text-style/1" => {
                "settings"
            }
            _ => return Err("Unsupported package action.".into()),
        };
        if !keys.insert(key) {
            return Err("Repeated action.".into());
        }
    }
    Ok(d)
}
fn descriptor(path: &Path) -> Result<Option<Descriptor>> {
    guard(path)?;
    let size = path.metadata()?.len();
    if size > rims::LIMIT {
        return Ok(None);
    }
    if size > 256 << 10 && !modfile::pack::has_json_manifest(path)? {
        return Ok(None);
    }
    let bytes = read(path, rims::LIMIT)?;
    let digest=hex(&bytes);
    if wings::PROVIDERS.iter().any(|p|digest==p.package) || digest==rims::approved() {
        let mut members = modfile::pack::reviewed_members(&bytes)?;
        let raw = members
            .remove("manifest.json")
            .ok_or("Missing descriptor")?;
        return Ok(Some(parse(&raw, true)?));
    }
    if size > 256 << 10 {
        return Err(
            "Unrecognized managed package. Use the complete reviewed download for this manager."
                .into(),
        );
    }
    let Ok(mut files) = modfile::pack::event_members(&bytes) else {
        return Ok(None);
    };
    let Some(raw) = files.remove("manifest.json") else {
        return Ok(None);
    };
    let meta: Value = serde_json::from_slice(&raw)?;
    if !meta["format"]
        .as_str()
        .is_some_and(|s| s.starts_with("gt99-manager/"))
    {
        return Ok(None);
    }
    if !files.is_empty() {
        return Err("Additional members require a reviewed package.".into());
    }
    Ok(Some(parse(&raw, false)?))
}
fn store(root: &Path) -> PathBuf {
    root.join("GT99Manager/packages")
}
fn files(root: &Path) -> Result<Vec<PathBuf>> {
    // Leave the previous standalone archive on disk for rollback. It is
    // not executable authority in this release or a second mod in the list.
    const RETIRED: &str = "fd29aa0847c2215ffb081bc2805949cad9e1b03ded0be6ba2006ce9b5cd75d2c.gtmod";
    let mut paths = library::list(&store(root), "gtmod")?;
    paths.retain(|path| path.file_name().and_then(|n|n.to_str())!=Some(RETIRED) &&
        !wings::PROVIDERS.iter().any(|p|p.retired.iter().any(|&(old,_)|
            path.file_stem().and_then(|n|n.to_str())==Some(old))));
    Ok(paths)
}
pub fn import(root: &Path, path: &Path) -> Result<Option<PathBuf>> {
    guard(path)?;
    let Some(d) = descriptor(path)? else {
        return Ok(None);
    };
    let dir = store(root);
    if library::list(&dir, "gtmod")?.len() >= 128 {
        return Err("Package directory is full.".into());
    }
    for p in files(root)? {
        if let Ok(Some(other)) = descriptor(&p)
            && other.id == d.id
        {
            if read(path, rims::LIMIT)? == read(&p, rims::LIMIT)? {
                return Ok(Some(p));
            }
            return Err("This package ID already exists. Keep one reviewed version.".into());
        }
    }
    let data = read(path, rims::LIMIT)?;
    let digest=hex(&data);
    if wings::PROVIDERS.iter().any(|p|(d.recipe==p.recipe)!=(digest==p.package)) ||
        (d.recipe == WHEEL) != (digest == rims::approved()) {
        return Err("Package changed during import".into());
    }
    space(root, data.len() as u64)?;
    let dest = dir.join(format!("{}.gtmod", hex(&data)));
    guard(&dest)?;
    fs::create_dir_all(dir)?;
    put(&dest, &data)?;
    Ok(Some(dest))
}
fn optional(p: &Path) -> Result<Vec<u8>> {
    guard(p)?;
    if p.try_exists()? {
        read(p, 1 << 20)
    } else {
        Ok(vec![])
    }
}
fn settings(root: &Path) -> Result<(String, String)> {
    let bytes = optional(&root.join("game.cfg"))?;
    let text = std::str::from_utf8(&bytes)?;
    let mut owner = String::new();
    let mut style = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("# GT99Manager text ") {
            if !owner.is_empty() || v.is_empty() {
                return Err("Invalid managed text setting.".into());
            }
            owner = v.into();
        }
        if let Some((key, v)) = line.split_once('=')
            && key.trim() == "text"
        {
            if !style.is_empty() {
                return Err("Multiple text settings in game.cfg.".into());
            }
            style = v.trim().into()
        }
    }
    if !owner.is_empty() && !matches!(style.as_str(), "smooth" | "pixel") {
        return Err("Managed text setting changed externally.".into());
    }
    Ok((owner, style))
}
fn capabilities(root: &Path, shop: &Value, events: bool) -> Result<BTreeSet<String>> {
    let mut have = BTreeSet::new();
    for t in 1..=4 {
        let p = root.join(format!("content/gt{t}/gt{t}/index.ovi"));
        guard(&p)?;
        if p.is_file() {
            have.insert(format!("content.gt{t}/1"));
        }
    }
    if events {
        have.insert("career.events/playback-2".into());
    }
    let mask=wings::selection(root)?;
    for p in wings::PROVIDERS.iter().filter(|p|p.bit&mask!=0){have.insert(p.capability.into());}
    if shop["active"] == true {
        have.insert("gtauto.rims/3".into());
    }
    if !settings(root)?.0.is_empty() {
        have.insert("menu.text/1".into());
    }
    Ok(have)
}
fn reason(d: &Descriptor, have: &BTreeSet<String>, on: bool, style: &str) -> Option<String> {
    if on {
        return None;
    }
    for r in &d.requires {
        if !have.contains(&r.capability) {
            return Some(format!("Requires {}. {}", r.capability, r.reason));
        }
    }
    for c in &d.conflicts {
        if have.contains(&c.capability) {
            return Some(format!("Conflicts with {}. {}", c.capability, c.reason));
        }
    }
    if d.recipe == TEXT && !style.is_empty() {
        return Some(
            "Another setting already owns text in game.cfg. Keep your setting or remove it first."
                .into(),
        );
    }
    None
}
// A missing archive affects only its own install/refresh actions. These
// descriptors are for an already verified layer and can only turn it off.
// Their identity and text come from reviewed manifests, never a receipt.
fn detached<'a>(active: &BTreeSet<String>, loaded: impl Iterator<Item=&'a Descriptor>) -> Result<Vec<Descriptor>> {
    let mut present = BTreeSet::new();
    for d in loaded {present.insert(d.recipe.as_str());}
    let mut rows=Vec::new();
    let wheel=(WHEEL,"gtauto.rims/3",include_bytes!("recovery-rims.json").as_slice());
    for (recipe, capability, raw) in std::iter::once(wheel).chain(
        wings::PROVIDERS.iter().map(|p|(p.recipe,p.capability,p.descriptor))) {
        if active.contains(capability) && !present.contains(recipe) {
            let mut d=parse(raw,true)?;
            d.actions.clear();
            rows.push(d);
        }
    }
    Ok(rows)
}
pub fn rows(root: &Path, shop: &Value, events: bool, out: &mut Vec<Value>) -> Result<bool> {
    let have = capabilities(root, shop, events)?;
    let (owner, style) = settings(root)?;
    let items: Vec<_> = files(root)?
        .into_iter()
        .map(|p| {
            let d = descriptor(&p);
            (p, d)
        })
        .collect();
    for d in detached(&have,items.iter().filter_map(|(_,r)|r.as_ref().ok()?.as_ref()))? {
        out.push(json!({"kind":"managed","name":d.name,"id":d.id,"path":store(root).join(&d.id),
            "version":"local","required":"Local installation","title":"Enabled • archive missing",
            "description":"The installed extension was verified. You can disable it now. Other mods and Events remain available.",
            "info":"Use Add mod to import its matching .gtmod before refreshing or enabling it again.",
            "staged":true,"stale":false,"output":""}));
    }
    for (p, entry) in &items {
        let d = match entry {
            Ok(Some(d))
                if items
                    .iter()
                    .filter(|(_, r)| matches!(r,Ok(Some(other)) if other.id==d.id))
                    .count()
                    == 1 =>
            {
                d
            }
            _ => {
                out.push(json!({"kind":"blocked","name":p.file_name().and_then(|s|s.to_str()),"path":p,"reason":entry.as_ref().err().map(|e|e.to_string()).unwrap_or("Invalid or duplicate package.".into())}));
                continue;
            }
        };
        let wheel = d.recipe == WHEEL;
        let cosmetic=wings::provider(&d.recipe);
        let on = if let Some(p)=cosmetic {have.contains(p.capability)}else if wheel {
            shop["active"] == true
        } else {
            owner == d.id
        };
        let update=on && cosmetic.is_some_and(|p|wings::stale(root,p).unwrap_or(false));
        let stale = update || (wheel && rims::stale(root, shop));
        let blocked = reason(d, &have, on, &style);
        let secondary = d.actions.iter().find_map(|a| match a {
            Action::Refresh { .. } if stale => Some("refresh"),
            Action::Settings { .. } if on => Some("settings"),
            _ => None,
        });
        let secondary=if update{Some("refresh")}else{secondary};
        let info = if let Some(usage) = &d.usage {
            usage.clone()
        } else if wheel {
            "See the package instructions for in-game controls.".into()
        } else if on {
            format!("Menu text is {style}. Change the style in Settings.")
        } else {
            "Changes only the text style in game.cfg. No initialization required.".to_string()
        };
        out.push(json!({"kind":"managed","path":p,"id":d.id,"name":d.name,"version":d.version,"description":d.description,
        "title":if wheel||cosmetic.is_some(){"Cosmetic  /  Reviewed game extension"}else{"Cosmetic  /  Display setting"},
        "info":info,"reason":blocked,"staged":on,"stale":stale,"secondary":secondary,
        "required":if wheel{"GT2 required"}else{"Retail 0.9.3"},"output":if wheel||cosmetic.is_some(){""}else{&style}}))
    }
    Ok(!owner.is_empty()||wings::PROVIDERS.iter().any(|p|have.contains(p.capability)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_schema() {
        let raw = include_str!("../manager/packages/SmoothText.json");
        assert!(parse(raw.as_bytes(), false).is_ok());
        for bad in [
            raw.replace("settings", "execute"),
            raw.replace("menu-text/1", "wheel-shop/3"),
            raw.replace("package-1", "package-9"),
            raw.replace("text-style/1", "../tool.exe"),
            raw.replacen("{", "{\"script\":\"cmd\",", 1),
        ] {
            assert!(parse(bad.as_bytes(), false).is_err())
        }
        assert_eq!(rims::approved().len(), 64);
    }
}

// Only the manager's tagged line is owned. Keep every unrelated byte, including
// the original final newline state. An external edit blocks destructive cleanup.
fn style_bytes(root: &Path, id: &str, value: &str) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    let cfg = root.join("game.cfg");
    let before = optional(&cfg)?;
    let (owner, style) = settings(root)?;
    let mut data = before.clone();
    let mut exists = cfg.try_exists()?;
    if !owner.is_empty() {
        if id != owner {
            return Err("Another package owns menu text.".into());
        }
        let mark = format!("# GT99Manager text {id}\r\ntext = {style}\r\n");
        let old = std::str::from_utf8(&data)?;
        let start = old
            .find(&mark)
            .ok_or("Managed setting was edited. Keep game.cfg and review the text lines.")?;
        let at = if old[..start].ends_with("# GT99Manager new\r\n") {
            exists = false;
            start - "# GT99Manager new\r\n".len()
        } else if old[..start].ends_with("\r\n# GT99Manager join\r\n") {
            start - "\r\n# GT99Manager join\r\n".len()
        } else {
            start
        };

        data.drain(at..start + mark.len());
    } else if !style.is_empty() {
        return Err("Existing text setting is not managed.".into());
    }
    if !value.is_empty() {
        if !matches!(value, "smooth" | "pixel") {
            return Err("Unsupported text style.".into());
        }
        if !exists && data.is_empty() {
            data.extend(b"# GT99Manager new\r\n")
        } else if !data.is_empty() && !data.ends_with(b"\n") {
            data.extend(b"\r\n# GT99Manager join\r\n")
        }
        data.extend(format!("# GT99Manager text {id}\r\ntext = {value}\r\n").as_bytes());
    }
    Ok((
        before,
        if data.is_empty() && !exists {
            None
        } else {
            Some(data)
        },
    ))
}
fn set_style(root: &Path, id: &str, value: &str) -> Result<()> {
    let (before, after) = style_bytes(root, id, value)?;
    let file = root.join("game.cfg");
    let temp = root.join(format!("GT99Manager/text-{}.part", std::process::id()));
    absent(&temp)?;
    if let Some(bytes) = &after {
        put(&temp, bytes)?;
    }
    if optional(&file)? != before {
        return Err("Settings changed during review.".into());
    }
    if after.is_some() {
        fs::rename(temp, file)?
    } else {
        fs::remove_file(file)?
    }
    Ok(())
}

struct Plan {
    op: String,
    id: String,
    desc: Option<String>,
    report: Value,
}
fn plan(root: &Path, args: &[String]) -> Result<Plan> {
    let [op, id, extra @ ..] = args else {
        return Err("Missing plan selection".into());
    };
    let current = wings::base(root)?;
    let mask=wings::selection(root)?;let mut next_mask=mask;
    let shop = rims::info(root, &current)?;
    let on = shop["active"] == true;
    let base = fingerprint_of(root, &shop)?;
    let events = base != STOCK;
    if events && id != "@restore" {
        reader_of(root, &base)?;
    }
    let (owner, style) = settings(root)?;
    let have = capabilities(root, &shop, events)?;
    let mut proof = vec![];
    if root
        .components()
        .any(|x| matches!(x, std::path::Component::ParentDir))
    {
        return Err("Select a local installation.".into());
    }
    let mut selected = None;
    let mut all = vec![];
    for path in files(root)? {
        if let Ok(Some(d)) = descriptor(&path) {
            proof.push(hex(&read(&path, rims::LIMIT)?));
            all.push(d);
        }
    }
    let orphaned=detached(&have,all.iter())?;
    if orphaned.iter().any(|d|d.id==*id) && op!="disable" {
        return Err("Import the matching archive to install or refresh this extension.".into())
    }
    all.extend(orphaned);
    let mut replacement=None;
    let mut extra_cache = 0;
    let mut mounts = 0;
    let mut tool_bytes = 0;
    let managed_bytes = |relative: &str| -> Result<i64> {
        let dir = root.join(relative);
        guard(&dir)?;
        let mut total = 0;
        if dir.is_dir() {
            for item in fs::read_dir(dir)? {
                let path = item?.path();
                guard(&path)?;
                total += path.metadata()?.len() as i64;
            }
        }
        Ok(total)
    };
    let active_mounts = if on {
        managed_bytes("RIMS/renderer")? + managed_bytes("content/gt2/gtl")?
    } else {
        0
    };
    let mut image = false;
    let mut next_events = events;
    let mut next_shop = on;
    let mut config_delta = 0i64;
    let mut message = String::new();
    let mut job = String::new();
    let mut page = None;
    let mut action = op.clone();
    if id == "@restore" && op == "restore" && extra.is_empty() {
        image = on || events || mask!=0;next_mask=0;
        next_events = false;
        next_shop = false;
        if !owner.is_empty() {
            let (prev, next) = style_bytes(root, &owner, "")?;
            config_delta = next.map_or(0, |b| b.len()) as i64 - prev.len() as i64;
        }
        message.push_str("Restore the verified original and pause managed packages. Purchases, saves, designs and event selections stay on disk.");
    } else if id == "@events" && matches!(op.as_str(), "enable" | "disable" | "install") {
        if (op == "disable") != events {
            return Err("Events selection changed. Refresh.".into());
        }
        if op == "install" {
            let [path, digest] = extra else {
                return Err("Choose an event.".into());
            };
            let file = Path::new(path);
            guard(file)?;
            if file
                .components()
                .any(|c| c == std::path::Component::ParentDir)
            {
                return Err("Invalid page path.".into());
            }
            if !file.starts_with(root.join("EVENTS")) && !file.starts_with(root.join("MODS")) {
                return Err("Import the event first.".into());
            }
            page = Some((path, digest, hex(&read(file, 2 << 20)?)));
        } else if !extra.is_empty() {
            return Err("Invalid Events request.".into());
        }
        image = true;
        next_events = !events;
        if next_events {
            compatibility::settings(root)?;
            content::career(root)?;
            absent(&root.join("EVENTS/GT99LAB/Reader.exe.config"))?;
            let existing = library::list(&root.join("EVENTS"), "json")?;
            for p in &existing {
                proof.push(hex(&read(p, 2 << 20)?))
            }
            message = format!(
                "Enable custom events with the verified launch reader. {} existing JSON files may also activate. Other packages stay selected.",
                existing.len()
            );
        } else {
            message.push_str("Pause all custom events. Selections and progress are retained.")
        }
    } else {
        let mut matches = all.iter().filter(|d| d.id == *id);
        let d = matches
            .next()
            .ok_or("Unknown package. Refresh the library.")?;
        if matches.next().is_some() {
            return Err("Duplicate package ID.".into());
        }
        let wheel = d.recipe == WHEEL;
        let active = if let Some(p)=wings::provider(&d.recipe) {mask&p.bit!=0}else if wheel { on } else { owner == d.id };
        if let Some(r) = reason(d, &have, active, &style) {
            return Err(r.into());
        }
        match op.as_str() {
            "enable" if !active && extra.is_empty() => {}
            "disable" if active && extra.is_empty() => {}
            "refresh" if active && wheel && rims::stale(root, &shop) && extra.is_empty() => {}
            "refresh" if active && extra.is_empty() && wings::provider(&d.recipe).is_some() => {
                let p=wings::provider(&d.recipe).unwrap();
                // Bind the review token to the specific old revision being refreshed.
                let old=wings::previous(root,p)?.ok_or("Already current.")?;
                proof.push(old.to_owned());
                replacement=Some((p.bytes,root.join("GT99Manager").join(p.module).metadata()?.len() as i64));
            }
            "settings"
                if active
                    && !wheel
                    && d.actions
                        .iter()
                        .any(|a| matches!(a, Action::Settings { .. }))
                    && extra.len() == 1 => {}
            _ => return Err("Action unavailable. Refresh the selected package.".into()),
        }
        if let Some(p)=wings::provider(&d.recipe) {
            image=replacement.is_none();
            if op=="refresh" {
                message=format!("Refresh {} to {}. Only the verified renderer changes. The game, saves and installed choices stay in place.",d.name,d.version);
            }else if op=="enable" {
                if !matches!(base.as_str(),STOCK|compatibility::PATCHED){return Err("Restore earlier Events support first.".into())}
                next_mask|=p.bit;
                message=format!("Enable {}. Uses installed content. Choices stay beside the game in {}. Other selections stay active.",d.name,p.side);
            }else{
                next_mask&=!p.bit;
                message=format!("Disable {}. Preserve per-car choices, saved careers and other selections.",d.name);
            }
        }else if wheel {
            image = true;
            next_shop = op != "disable";
            if next_shop {
                if !matches!(shop["base"].as_str(), Some(STOCK | compatibility::PATCHED)) {
                    return Err("Restore older Events support before upgrading.".into());
                }
                let (missing, cache, renderer, compiler) = rims::estimate(root, &shop)?;
                tool_bytes = compiler;
                extra_cache = cache;
                // Shop, support tables and shader are unchanged. Include this build's DLL.
                mounts = 652_478 + renderer;
                job = if missing.is_empty() {
                    "Reuse verified designs. No title compilation expected.".into()
                } else {
                    format!(
                        "Prepare {} now. Time depends on your installed content.",
                        missing.join(", ")
                    )
                };
                message = format!(
                    "{} {} for this installation. Uses reviewed compiler and game DLL. {}",
                    if active { "Refresh" } else { "Enable" },
                    d.name,
                    job
                );
            } else {
                message.push_str("Remove the shop and renderer. Purchases stay with each car. Choose Original before playing without the extension.")
            }
        } else {
            let val = if op == "disable" {
                ""
            } else if op == "settings" {
                &extra[0]
            } else {
                "smooth"
            };
            let (before, after) = style_bytes(root, id, val)?;
            config_delta = after.map_or(0, |a| a.len()) as i64 - before.len() as i64;
            message = format!(
                "{} — {}. Only the managed text setting in game.cfg changes. No executable patch.",
                d.name,
                if val.is_empty() {
                    "restore original style"
                } else {
                    val
                }
            );
            action = val.to_string();
        }
        selected = Some(d.recipe.clone())
    }
    for d in &all {
        if d.id == *id || id == "@restore" {
            continue;
        }
        let active = wings::provider(&d.recipe).is_some_and(|p|p.bit&mask!=0) || (d.recipe == WHEEL && on) || (d.recipe == TEXT && owner == d.id);
        if active {
            for need in &d.requires {
                if (need.capability == "career.events/playback-2" && !next_events)
                    || wings::PROVIDERS.iter().any(|p|need.capability==p.capability && p.bit&next_mask==0) || (need.capability == "gtauto.rims/3" && !next_shop)
                {
                    return Err(format!(
                        "{} requires {}. {}",
                        d.name, need.capability, need.reason
                    )
                    .into());
                }
            }
            if let Some(c) = d.conflicts.iter().find(|c| {
                (next_events && c.capability == "career.events/playback-2")
                    || wings::PROVIDERS.iter().any(|p|c.capability==p.capability && p.bit&next_mask!=0) || (next_shop && c.capability == "gtauto.rims/3")
            }) {
                return Err(
                    format!("{} conflicts with {}. {}", d.name, c.capability, c.reason).into(),
                );
            }
        }
    }
    let backup = root.join("EVENTS/GT99LAB/game.093.original");
    guard(&backup)?;
    let has_backup = backup.try_exists()?;
    let legacy = on && !has_backup && rims::stock_path(root).is_file();
    if legacy {
        verify(&rims::stock_path(root), STOCK)?;
    }
    if image && has_backup {
        verify(&backup, STOCK)?
    }
    let stock = 57_074_688i64;
    let new_backup = if image && !has_backup && !legacy && (next_events || next_shop || next_mask!=0) {
        stock
    } else {
        0
    };
    let reader_path = root.join("EVENTS/GT99LAB/Reader.exe");
    guard(&reader_path)?;
    let reader = if next_events && !events {
        if reader_path.try_exists()? {
            verify(&reader_path, compatibility::READER)?;
            0
        } else {
            129536
        }
    } else {
        0
    };
    let retired_reader = if events && !next_events && reader_path.is_file() {
        reader_path.metadata()?.len() as i64
    } else {
        0
    };
    let candidate = if image {
        stock
            + if next_events { 138752 } else { 0 }
            + if next_shop {
                if on {
                    current.len() as i64 - stock - if events { 138752 } else { 0 }
                } else {
                    2_803_712
                }
            } else {
                0
            }
    } else {
        0
    };
    let cfg = optional(&root.join("game.cfg"))?;
    let provider_delta=wings::size(next_mask)-wings::size(mask);
    let peak = if image {
        new_backup + reader + candidate + extra_cache + mounts + tool_bytes + provider_delta.max(0) + if next_mask|mask!=0 {8704}else{0}
    } else {
        cfg.len() as i64 + config_delta.max(0)
    };
    let kept = new_backup + provider_delta + if next_mask!=0 {if next_shop{1536}else{8704}}else{0} - if mask!=0 {if on{1536}else{8704}}else{0}
        + reader
        + extra_cache
        + if image {
            candidate - current.len() as i64
        } else {
            0
        }
        + if mounts > 0 {
            mounts - active_mounts
        } else if on && !next_shop {
            -active_mounts
        } else {
            0
        }
        - retired_reader
        + config_delta;
    let (peak,kept)=replacement.map_or((peak,kept),|(new,old)|(new,new-old));
    let mut stamps = vec![];
    for t in ["gt1/gt1", "gt2/gt2", "gt2/meta", "gt3/gt3", "gt4/gt4"] {
        let p = root.join(format!("content/{t}/index.ovi"));
        guard(&p)?;
        if image && p.is_file() {
            stamps.push((t, hex(&read(&p, 64 << 20)?)))
        }
    }
    let token = hex(&serde_json::to_vec(&(
        root,
        args,
        hex(&current),mask,
        shop,
        proof,
        hex(&cfg),
        stamps,
        page,
        has_backup,
        peak,
        kept,
    ))?);
    Ok(Plan {
        op: action,
        id: id.clone(),
        desc: selected,
        report: json!({"token":token,"message":message,"peak":peak,"retained":kept,"image":image,"backup":new_backup,"job":job}),
    })
}
pub fn preflight(root: &Path, args: &[String]) -> Result<()> {
    let p = plan(root, args)?;
    println!("{}", p.report);
    Ok(())
}
fn free_space(root: &Path) -> Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    let dir: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: local path has a trailing NUL, free lives through the call.
    if unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            dir.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(free)
}
pub fn space(root: &Path, n: u64) -> Result<()> {
    if free_space(root)? < n + 1024 * 1024 {
        return Err(format!(
            "Not enough space on {}. Need about {} MiB including working room.",
            root.display(),
            n.div_ceil(1048576) + 1
        )
        .into());
    }
    Ok(())
}
pub fn apply(root: &Path, args: &[String]) -> Result<()> {
    let [token, selection @ ..] = args else {
        return Err("Review changes before applying.".into());
    };
    library::idle(root)?;
    let _lock = transaction::lock(root)?;
    let p = plan(root, selection)?;
    if p.report["token"] != *token {
        return Err("Installation or package changed. Please review again.".into());
    }
    space(
        root,
        p.report["peak"].as_u64().ok_or("Invalid disk estimate")?,
    )?;
    progress("Verifying the selected changes…")?;
    match p.id.as_str() {
        "@events" if p.op == "install" => route(&[
            "install".to_string(),
            root.to_string_lossy().into_owned(),
            selection[2].clone(),
            "--allow-patch".into(),
            selection[3].clone(),
        ]),
        "@events" => compatibility::change(root, p.op == "enable"),
        "@restore" => {
            let (owner, style) = settings(root)?;
            if !owner.is_empty() {
                set_style(root, &owner, "")?
            }
            let result = route(&[
                "restore".to_string(),
                root.to_string_lossy().into_owned(),
                "--confirm".into(),
            ]);
            if result.is_err() && !owner.is_empty() {
                set_style(root, &owner, &style)?
            }
            result
        }
        _ => match p.desc.ok_or("Missing descriptor")?.as_str() {
            r if p.op=="refresh" && wings::provider(r).is_some()=>wings::refresh(root,wings::provider(r).unwrap()),
            r if wings::provider(r).is_some() => wings::change(root,Some(r),p.op=="enable"),
            WHEEL => rims::change(
                root,
                match p.op.as_str() {
                    "enable" => "install",
                    "disable" => "remove",
                    _ => "refresh",
                },
            ),
            TEXT => set_style(root, &p.id, &p.op),
            _ => Err("Unavailable recipe.".into()),
        },
    }
}
pub fn progress(message: &str) -> Result<()> {
    eprintln!("@progress {message}");
    use std::sync::atomic::Ordering;
    if CANCEL.load(Ordering::Relaxed) {
        return Err("Canceled before publication. Finished design files can be reused.".into());
    }
    Ok(())
}
static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn listen() {
    std::thread::spawn(|| {
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_ok() && line.trim() == "cancel" {
            CANCEL.store(true, std::sync::atomic::Ordering::Relaxed)
        }
    });
}

#[cfg(test)]
mod setting_tests {
    use super::*;
    #[test]
    fn settings_roundtrip_and_foreign_ownership() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("gt99-setting-{}", std::process::id()));
        fs::create_dir(&dir)?;
        fs::create_dir(dir.join("GT99Manager"))?;
        let cfg = dir.join("game.cfg");
        for base in [None, Some(""), Some("hud = on"), Some("other = a\r\n")] {
            if let Some(s) = base {
                fs::write(&cfg, s)?;
            }
            set_style(&dir, "a.test", "smooth")?;
            assert!(set_style(&dir, "other.test", "pixel").is_err());
            set_style(&dir, "a.test", "pixel")?;
            set_style(&dir, "a.test", "")?;
            assert_eq!(fs::read_to_string(&cfg).ok().as_deref(), base);
        }
        fs::write(&cfg, "text = smooth")?;
        assert!(set_style(&dir, "a.test", "pixel").is_err());
        assert_eq!(fs::read_to_string(&cfg)?, "text = smooth");
        fs::remove_file(cfg)?;
        fs::remove_dir(dir.join("GT99Manager"))?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
