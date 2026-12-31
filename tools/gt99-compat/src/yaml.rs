//! Native event sources are ordinary YAML. Only the derived JSON is consumed
//! by retail. A receipt binds it to the exact approved bytes and input path.
use super::*;
#[cfg(test)]
use ovol::models::records::league::EventWords;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod author;

pub use author::edit;

const LIMIT: u64 = 256 << 10;
pub fn accepts(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"))
}

fn name(path: &Path) -> Result<&str> {
    let s = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Choose a named local file.")?;
    if s.is_empty()
        || s.starts_with('.')
        || s.ends_with([' ', '.'])
        || s.contains([':', '\\', '/'])
        || s.chars().any(char::is_control)
        || s.eq_ignore_ascii_case("GT99LAB")
    {
        return Err("Choose a regular file or event folder.".into());
    }
    Ok(s)
}

fn page(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("page.yaml"))
}

struct Source {
    files: BTreeMap<String, Vec<u8>>,
    page: bool,
    key: String,
}

impl Source {
    fn load(path: &Path) -> Result<Self> {
        guard(path)?;
        let mut files = BTreeMap::new();
        let key = if page(path) {
            let folder = path.parent().ok_or("Select the page folder.")?;
            let key = name(folder)?;
            let mut remaining = LIMIT;
            for item in fs::read_dir(folder)? {
                let file = item?.path();
                if !accepts(&file) {
                    continue;
                }
                if files.len() >= 13 {
                    return Err("A page can contain up to 12 numbered events.".into());
                }
                let bytes = read(&file, remaining)?;
                remaining -= bytes.len() as u64;
                let member = if page(&file) { "page.yaml" } else { name(&file)? };
                if files.insert(member.to_string(), bytes).is_some() {
                    return Err("Duplicate YAML file.".into());
                }
            }
            if !files.contains_key("page.yaml") {
                return Err("Missing page.yaml".into());
            }
            key
        } else {
            let key = name(path)?;
            files.insert(key.into(), read(path, LIMIT)?);
            key
        };
        Ok(Self {
            files,
            page: page(path),
            key: key.into(),
        })
    }

    fn compile(&self, root: &Path) -> Result<playback::Export> {
        self.build(root, None)
    }
    fn build(&self, root: &Path, refine: Option<&str>) -> Result<playback::Export> {
        let (words, _, _) = content::words(root)?;
        let plain = self.plain()?;
        self.plan(root, refine, &words, plain)
    }

    fn plain(&self) -> Result<BTreeMap<String, String>> {
        let mut plain = BTreeMap::new();
        for (key, data) in &self.files {
            let raw = std::str::from_utf8(data).map_err(|_| format!("{key} must be UTF-8."))?;
            plain.insert(key.clone(), raw.trim_start_matches('\u{feff}').to_string());
        }
        Ok(plain)
    }

    fn plan(
        &self,
        root: &Path,
        refine: Option<&str>,
        words: &ovol::models::records::league::EventWords,
        plain: BTreeMap<String, String>,
    ) -> Result<playback::Export> {
        let mut plans = assets::leagues::standalone::<grid::Options>(plain, words)?;
        if let Some(id) = refine {
            let ai = plans
                .iter_mut()
                .find(|(p, _)| p.event.id == id)
                .and_then(|(_, opt)| opt.ai.as_mut())
                .ok_or("Select a fitted event.")?;
            ai.refine = true;
        }
        let owner = if self.page {
            format!("page/{}", self.key.to_lowercase())
        } else {
            format!("event/{}", plans[0].0.event.id)
        };
        playback::compile(root, &owner, &plans, false)
    }

    fn digest(&self) -> String {
        let mut combined = Vec::new();
        for (key, bytes) in &self.files {
            combined.extend_from_slice(key.as_bytes());
            combined.push(0);
            combined.extend_from_slice(hex(bytes).as_bytes());
        }
        hex(&combined)
    }
    fn store(&self, dir: &Path) -> Result<()> {
        let dest = dir.join(&self.key);
        guard(&dest)?;
        fs::create_dir_all(dir)?;
        if dest.try_exists()? {
            let path = if self.page { dest.join("page.yaml") } else { dest };
            if Self::load(&path)?.files != self.files {
                return Err(
                    "A different source already exists here. Edit the installed YAML or choose another name.".into(),
                );
            }
            return Ok(());
        }
        if !self.page {
            return put(&dest, &self.files[&self.key]);
        }
        // The library ignores hidden pending folders. The complete page is
        // published in a single no-replace move after all files are durable.
        let staging = dir.join(format!(".pending-{}-{}", std::process::id(), &self.digest()[..12]));
        fs::create_dir(&staging)?;
        for (name, data) in &self.files {
            put(&staging.join(name), data)?;
        }
        publish(&staging, &dest)
    }
}

pub fn import(root: &Path, path: &Path) -> Result<()> {
    let source = Source::load(path)?;
    source.compile(root)?;
    source.store(&root.join("EVENTS"))
}

struct Binding {
    json: PathBuf,
    receipt: PathBuf,
}
impl Binding {
    fn at(root: &Path, path: &Path) -> Result<Self> {
        let events = root.join("EVENTS");
        let file = if page(path) {
            path.parent().ok_or("Select page.yaml")?
        } else {
            path
        };
        if file.parent() != Some(events.as_path()) {
            return Err("Add this YAML to Events before enabling it.".into());
        }
        let token = hex(name(file)?.to_lowercase().as_bytes());
        let json = events.join(format!("zz-yaml-{token}.json"));
        let receipt = events.join("GT99LAB").join(format!("{token}.yaml-receipt"));
        guard(&json)?;
        guard(&receipt)?;
        Ok(Self { json, receipt })
    }
    fn active(&self) -> Result<Option<String>> {
        if !self.json.try_exists()? {
            return Ok(None);
        }
        let bytes = read(&self.json, 2_000_000)?;
        let record = read(&self.receipt, 256)
            .map_err(|_| "Missing event receipt. Move the conflicting JSON out of EVENTS first.")?;
        if record != format!("yaml/1 {}", hex(&bytes)).as_bytes() {
            return Err(
                "The managed JSON was edited. It has been left alone. Move it outside EVENTS before continuing.".into(),
            );
        }
        Ok(Some(hex(&bytes)))
    }

    fn disable(&self, approved: Option<&str>) -> Result<()> {
        if let Some(hash) = self.active()? {
            if approved.is_some_and(|token| token != hash) {
                return Err("Event changed. Refresh before disabling.".into());
            }
            fs::remove_file(&self.json)?;
            fs::remove_file(&self.receipt)?;
        }
        Ok(())
    }

    fn enable(&self, root: &Path, out: &playback::Export) -> Result<()> {
        let home = root.join("EVENTS/GT99LAB");
        let checksum = hex(&out.data);
        if let Some(active) = self.active()? {
            if active == checksum {
                return Ok(());
            }
            return Err("Disable the old version first. Its approved playback is still active.".into());
        }
        validate(root, out)?;
        // Staging order makes an interrupted publish inert. Clean up only an
        // orphan receipt in our own namespace with the expected structure.
        let receipt = format!("yaml/1 {checksum}");
        if self.receipt.try_exists()? {
            let old = String::from_utf8(read(&self.receipt, 256)?)?;
            if !old
                .strip_prefix("yaml/1 ")
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err("Invalid event receipt. Recover EVENTS/GT99LAB before retrying.".into());
            }
            fs::remove_file(&self.receipt)?;
        }
        guard(&home)?;
        put(&self.receipt, receipt.as_bytes())?;
        put(&self.json, &out.data)
    }
}

fn validate(root: &Path, out: &playback::Export) -> Result<()> {
    let playback: Value = serde_json::from_slice(&out.data)?;
    if playback["playback"]["version"] == 2
        && !matches!(
            fingerprint(root)?.as_str(),
            STOCK | compatibility::PATCHED
        )
    {
        return Err("This championship needs event support 1.1. Close GT99, choose Restore original, then enable the page to review the new patch. Keep EVENTS and all saved progress.".into());
    }
    let home = root.join("EVENTS/GT99LAB");
    if home.join("progress-ids.txt").try_exists()? {
        for line in out.ledger.lines() {
            library::history(&home, line)?;
        }
    }
    let own = playback;
    let ids = |v: &Value| {
        v["events"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["id"].as_str().map(str::to_owned))
            .collect::<BTreeSet<_>>()
    };
    let expected = ids(&own);
    let mut events = expected.len();
    let mut packs = 1;
    let files = library::list(&root.join("EVENTS"), "json")?;
    if files.len() >= 128 {
        return Err("Event support can scan at most 128 JSON files. Move unused packs outside EVENTS first.".into());
    }
    for file in files {
        let Ok(bytes) = read(&file, 2_000_000) else { continue };
        let Ok(other) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if other["format"] != "gt99-pack/1" || !other["playback"].is_object() {
            continue;
        }
        let found = ids(&other);
        if other["id"] == own["id"]
            || other["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(own["name"].as_str().unwrap_or_default()))
            || !found.is_disjoint(&expected)
        {
            return Err(format!(
                "Duplicate page or event ID with {}. Disable one copy first.",
                name(&file)?
            )
            .into());
        }
        events += found.len();
        packs += 1;
    }
    if events > 12 || packs > 6 {
        return Err("Retail capacity is six packs and twelve events. Disable another pack first.".into());
    }
    Ok(())
}
fn describe(root: &Path, path: &Path, row: &mut Value) -> Result<()> {
    if page(path) && path.parent() == Some(root.join("EVENTS").as_path()) {
        return Err("Move page.yaml and its numbered events into a named subfolder of EVENTS.".into());
    }
    let binding = Binding::at(root, path)?;
    let active = binding.active()?;

    let result = Source::load(path).and_then(|s| s.compile(root).map(|e| (s, e)));
    let (source, export) = match result {
        Ok(pair) => pair,
        Err(err) if active.is_some() => {
            row["stale"] = json!(true);
            row["title"] = json!("Last enabled version retained");
            row["reason"] = json!(err.to_string());
            row["info"] = json!(err.to_string());
            row["kind"] = json!("event");
            row["staged"] = json!(true);
            row["digest"] = json!(active);
            row["output"] = json!(name(&binding.json)?);
            return Ok(());
        }
        Err(err) => return Err(err),
    };
    *row = export.preview.clone();

    row["kind"] = json!("event");
    row["staged"] = json!(active.is_some());
    row["output"] = json!(name(&binding.json)?);
    let token = export.token(source.digest().as_bytes());
    if let Some(hash) = active {
        row["stale"] = json!(hash != hex(&export.data));
        row["digest"] = json!(hash);
        row["resume"] = json!(token);
    } else {
        row["review"] = json!(source.digest());
        row["digest"] = json!(token);
        validate(root, &export)?;
    }
    Ok(())
}

pub fn refine(root: &Path, path: &Path, approved: &str, id: &str) -> Result<()> {
    guard(path)?;
    if Binding::at(root, path)?.active()?.is_some() {
        return Err("Disable the event before refinement.".into());
    }
    let source = Source::load(path)?;
    if source.digest() != approved {
        return Err("YAML changed. Refresh and review before measuring.".into());
    }
    source.build(root, Some(id))?;
    Ok(())
}

pub fn scan(root: &Path, rows: &mut Vec<Value>) -> Result<()> {
    let events = root.join("EVENTS");
    guard(&events)?;
    if !events.try_exists()? {
        return Ok(());
    }
    let mut inputs = Vec::new();
    for item in fs::read_dir(&events)? {
        let path = item?.path();
        if name(&path).is_err() {
            continue;
        }
        if accepts(&path) {
            inputs.push(path);
        } else if guard(&path).is_ok() && path.is_dir() && path.join("page.yaml").is_file() {
            inputs.push(path.join("page.yaml"));
        }
        if inputs.len() > 128 {
            return Err("Keep at most 128 YAML files or pages in EVENTS.".into());
        }
    }
    inputs.sort();
    for path in inputs {
        let mut row = json!({});
        if let Err(err) = describe(root, &path, &mut row) {
            row["kind"] = json!("blocked");
            row["reason"] = json!(err.to_string());
            row["info"] = json!(err.to_string());
        }
        if row["name"].is_null() {
            row["name"] = json!(
                if page(&path) {
                    path.parent().and_then(Path::file_name)
                } else {
                    path.file_name()
                }
                .and_then(|s| s.to_str())
            );
        }
        row["yaml"] = json!(true);
        row["page"] = json!(page(&path));
        row["path"] = json!(path);
        rows.push(row);
    }
    Ok(())
}

pub fn run(root: &Path, path: &Path, action: &str, approved: Option<&str>, patched: bool) -> Result<()> {
    guard(path)?;
    if action == "disable" {
        let _lock = super::sync_lock(&root.join("EVENTS/GT99LAB"))?;
        return Binding::at(root, path)?.disable(approved);
    }
    let source = Source::load(path)?;
    let out = source.compile(root)?;
    if action == "inspect" {
        println!("{}", out.summary);
        return Ok(());
    }
    let binding = Binding::at(root, path)?;
    if approved.is_some_and(|hash| hash != out.token(source.digest().as_bytes())) {
        return Err("Source or content changed after review. Refresh and try again.".into());
    }
    if binding.active()?.is_none() {
        validate(root, &out)?;
    }
    super::publish_event(root, action, patched, || {
        let _lock = super::sync_lock(&root.join("EVENTS/GT99LAB"))?;
        if Source::load(path)?.files != source.files {
            return Err("Source changed while enabling. Refresh and try again.".into());
        }
        binding.enable(root, &out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_events_use_the_native_compiler() {
        let words = EventWords::default();
        let single = include_str!("../manager/Samples/valley-run.yaml");
        let (sprint, _) = assets::leagues::standalone::<grid::Options>(
            BTreeMap::from([("renamed.yml".into(), single.into())]),
            &words,
        )
        .unwrap()
        .remove(0);
        assert_eq!(sprint.event.id, "gtl-event-valley-run");
        assert_eq!(event_pack::sprint(&sprint).unwrap(), "gt2-short");
        let files = BTreeMap::from([
            (
                "page.yaml".into(),
                include_str!("../manager/Samples/club-cup/page.yaml").into(),
            ),
            (
                "02-laguna-club.yaml".into(),
                include_str!("../manager/Samples/club-cup/02-laguna-club.yaml").into(),
            ),
            (
                "01-autumn-club.yaml".into(),
                include_str!("../manager/Samples/club-cup/01-autumn-club.yaml").into(),
            ),
        ]);
        let plans = assets::leagues::standalone::<grid::Options>(files, &words)
            .unwrap()
            .into_iter()
            .map(|p| p.0)
            .collect::<Vec<_>>();
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].event.rules.len(), 2);
        assert_eq!(plans[1].prizes, ["gt2-brmcn"]);
        assert_eq!(plans[1].event.rewards.credits_by_place[0], 3500);
    }

    #[test]
    fn championship_scoring_and_dependencies() {
        let mut files: BTreeMap<String, String> = BTreeMap::from([
            (
                "page.yaml".into(),
                include_str!("../manager/Samples/championships/page.yaml").into(),
            ),
            (
                "01-hills-cup.yaml".into(),
                include_str!("../manager/Samples/championships/01-hills-cup.yaml").into(),
            ),
            (
                "02-paddock-run.yaml".into(),
                include_str!("../manager/Samples/championships/02-paddock-run.yaml").into(),
            ),
            (
                "03-champions-cup.yaml".into(),
                include_str!("../manager/Samples/championships/03-champions-cup.yaml").into(),
            ),
        ]);
        let words = EventWords::default();
        let plans = assets::leagues::standalone::<grid::Options>(files.clone(), &words).unwrap();
        assert_eq!(plans[0].0.event.rewards.points_by_place, [13, 7, 4]);
        assert!(plans[2].0.event.rewards.points_by_place.is_empty());
        let key = Some(plans[0].0.event.id.as_str());
        assert_eq!(plans[1].1.requires_finish.as_deref(), key);
        assert_eq!(plans[2].1.requires_win.as_deref(), key);
        let path = "01-hills-cup.yaml";
        let input = files[path].clone();
        for invalid in ["[]", "[1, 2]", "[-1]"] {
            files.insert(path.into(), input.replace("[13, 7, 4]", invalid));
            assert!(assets::leagues::standalone::<grid::Options>(files.clone(), &words).is_err());
        }
    }

    #[test]
    fn review_tracks_all_source_files() {
        let mut page = Source {
            key: "cup".into(),
            files: BTreeMap::from([
                ("page.yaml".into(), b"a".to_vec()),
                ("01-leg.yaml".into(), b"b".to_vec()),
            ]),
            page: true,
        };
        let before = page.digest();
        page.files.get_mut("01-leg.yaml").unwrap().push(b'c');
        assert_ne!(before, page.digest());
    }
}
