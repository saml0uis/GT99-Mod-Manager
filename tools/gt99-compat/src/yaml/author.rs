//! Visual editor boundary. No editor command can install support or enable playback.
use super::*;
#[path = "portable.rs"]
mod portable;
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    key: String,
    title: String,
    page: bool,
    events: Vec<Value>,
    revision: Option<String>,
}

fn leaf(s: &str) -> Result<()> {
    if s.len() > 96
        || s.is_empty()
        || s.starts_with('.')
        || s.ends_with([' ', '.'])
        || s.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        || ["CON", "PRN", "AUX", "NUL", "GT99LAB", "CLOCK$", "CONIN$", "CONOUT$"]
            .contains(&s.split('.').next().unwrap().to_uppercase().as_str())
        || ["COM", "LPT"]
            .iter()
            .any(|p| s.to_uppercase().starts_with(p) && s.split('.').next().unwrap().chars().count() == 4)
    {
        return Err("Use a short regular folder or file name without path separators or reserved names.".into());
    }
    Ok(())
}

// Quotes belong to string scalars, including numeric-looking content IDs.
// The native compiler reads every emitted page again before publication.
fn emit(value: &Value, indent: usize, out: &mut String) -> Result<()> {
    let tab = " ".repeat(indent);
    match value {
        Value::Object(map) if !map.is_empty() => {
            let mut keys = map.keys().collect::<Vec<_>>();
            let order = [
                "version",
                "id",
                "name",
                "format",
                "races",
                "opponents",
                "entry",
                "pays",
                "points",
                "title_bonus",
                "prize",
                "part_tier",
                "retail",
            ];
            keys.sort_by_key(|k| order.iter().position(|x| *x == k.as_str()).unwrap_or(99));
            for key in keys {
                if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                    return Err(format!("Invalid event field {key}").into());
                }
                let v = &map[key];
                out.push_str(&format!("{tab}{key}:"));
                if v.as_object().is_some_and(|m| !m.is_empty())
                    || v.as_array().is_some_and(|a| a.iter().any(Value::is_object))
                {
                    out.push('\n');
                    emit(v, indent + 2, out)?;
                } else {
                    out.push(' ');
                    out.push_str(&v.to_string());
                    out.push('\n');
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                out.push_str(&format!("{tab}- {}\n", item));
            }
        }
        _ => return Err("Expected an event mapping.".into()),
    }
    Ok(())
}
fn document(v: &Value) -> Result<Vec<u8>> {
    let mut text = String::new();
    emit(v, 0, &mut text)?;
    Ok(text.into_bytes())
}

impl Draft {
    fn path(&self, folder: &Path) -> PathBuf {
        let item = folder.join(&self.key);
        if self.page { item.join("page.yaml") } else { item }
    }
    fn source(&self) -> Result<Source> {
        leaf(&self.key)?;
        let key = Path::new(&self.key);
        if self.page == accepts(key)
            || page(key)
            || !(1..=12).contains(&self.events.len())
            || (!self.page && self.events.len() != 1)
        {
            return Err("Use a folder for 1–12 events or a single .yaml file.".into());
        }
        let mut files = BTreeMap::new();
        if self.page {
            files.insert("page.yaml".into(), document(&json!({"version":1,"name":self.title}))?);
        }
        for (i, event) in self.events.iter().enumerate() {
            let id = event["id"]
                .as_str()
                .and_then(|s| s.strip_prefix("gtl-event-"))
                .ok_or("Event IDs start with gtl-event-.")?;
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            {
                return Err("Use lower-case event IDs with digits or hyphens.".into());
            }
            let file = if self.page {
                format!("{:02}-{id}.yaml", i + 1)
            } else {
                self.key.clone()
            };
            leaf(&file)?;
            files.insert(file, document(event)?);
        }
        if files.values().map(Vec::len).sum::<usize>() > LIMIT as usize {
            return Err("Page exceeds 256 KiB.".into());
        }
        Ok(Source {
            files,
            page: self.page,
            key: self.key.clone(),
        })
    }
}
fn normalized(root: &Path, source: &Source) -> Result<Draft> {
    let plain = source.plain()?;
    let words = content::words(root)?.0;
    let plans = assets::leagues::standalone::<grid::Options>(plain.clone(), &words)?;
    if plans
        .iter()
        .any(|(p, _)| p.event.rewards.credits_by_place.len() != 6 || !matches!(p.grid, 6 | 8 | 10 | 12 | 16))
    {
        return Err(
            "This editor requires six payouts and 6, 8, 10, 12 or 16 starters. The original is unchanged.".into(),
        );
    }
    let title = plans[0].0.event.group.clone().ok_or("Missing title")?;
    let draft = Draft {
        title,
        key: source.key.clone(),
        page: source.page,
        events: assets::leagues::standalone_values(&plain)?,
        revision: None,
    };
    // Refuse unsupported shapes or coercions instead of presenting a lossy form.
    let normalized = draft.source()?;
    let reread = assets::leagues::standalone::<grid::Options>(normalized.plain()?, &words)?;
    for ((before, a), (after, b)) in plans.iter().zip(&reread) {
        if before != after || serde_json::to_value(a)? != serde_json::to_value(b)? {
            return Err("Flattening this YAML would change the event. Use the original source editor.".into());
        }
    }
    Ok(draft)
}

fn open(root: &Path, path: &Path) -> Result<()> {
    if !accepts(path) {
        return Err("Choose an event YAML or page.yaml.".into());
    }
    let source = Source::load(path)?;
    let draft = normalized(root, &source)?;
    let ledger = root.join("EVENTS/GT99LAB/progress-ids.txt");
    let history = if ledger.try_exists()? {
        String::from_utf8(read(&ledger, 1_000_000)?)?
    } else {
        String::new()
    };
    let played = draft
        .events
        .iter()
        .filter_map(|p| p["id"].as_str())
        .filter(|id| {
            let tag = format!("gtl-event-custom-y-{} ", &hex(id.as_bytes())[..28]);
            history.lines().any(|line| line.starts_with(&tag))
        })
        .collect::<Vec<_>>();
    let installed = draft.path(&root.join("EVENTS")) == path;
    let staged = installed && Binding::at(root, path)?.active()?.is_some();
    println!(
        "{}",
        json!({"title":draft.title,"key":draft.key,"page":draft.page,"events":draft.events,
        "revision":if installed{Some(source.digest())}else{None},"played":played,"staged":staged})
    );
    Ok(())
}

// Stage a whole page away from discovery, keep the previous revision and
// use no-replace moves. A failed second move tries to return the old page.
fn change(root: &Path, draft: &Draft, source: Option<&Source>) -> Result<Value> {
    let events = root.join("EVENTS");
    let target = events.join(&draft.key);
    let file = draft.path(&events);
    guard(&target)?;
    fs::create_dir_all(&events)?;
    let lock = events.join(".author.lock");
    guard(&lock)?;
    let mut opts = fs::OpenOptions::new();
    opts.create(true).truncate(false).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    let _lock = opts.open(lock)?;
    let home = events.join("GT99LAB");
    let _sync = if home.join("sync.lock").try_exists()? {
        Some(sync_lock(&home)?)
    } else {
        None
    };
    if Binding::at(root, &file)?.active()?.is_some() {
        return Err("Disable this page before replacing or archiving it.".into());
    }
    library::idle(root)?;
    if let Some(rev) = &draft.revision {
        let current = Source::load(&file)?;
        if current.digest() != *rev {
            return Err("Source changed since opening. Export a copy and reopen it.".into());
        }
        if current.page && fs::read_dir(&target)?.count() != current.files.len() {
            return Err("This page also contains non-YAML files. Export a new copy or move those files first.".into());
        }
    } else if target.try_exists()? || source.is_none() {
        return Err("Choose an unused page folder, or open the existing source from Events.".into());
    }
    let stamp = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
        std::process::id()
    );
    let staging = events.join(format!(".pending-{stamp}"));
    if let Some(s) = source {
        fs::create_dir(&staging)?;
        s.store(&staging)?;
    }
    let mut backup = None;
    if let Some(rev) = &draft.revision {
        let history = events.join(".versions").join(stamp);
        guard(&history)?;
        fs::create_dir_all(&history)?;
        let old = history.join(&draft.key);
        if Source::load(&file)?.digest() != *rev {
            return Err("Source changed during save. Refresh first.".into());
        }
        publish(&target, &old)?;
        backup = Some(old);
    }
    if source.is_some() {
        if let Err(e) = publish(&staging.join(&draft.key), &target) {
            if let Some(old) = &backup
                && publish(old, &target).is_err()
            {
                return Err(format!("Save failed. Recover the previous source from {}.", old.display()).into());
            }
            return Err(e);
        }
        let _ = fs::remove_dir(staging);
    }
    Ok(json!({"path":file,"backup":backup}))
}
// A championship shares one fitted field. Use the same inputs as playback
// without constructing a playable page or requiring the other rounds to exist.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridDraft {
    id: String,
    track: String,
    grid: usize,
    ai: grid::Ai,
}

fn preview_grid(root: &Path, path: &Path) -> Result<()> {
    let draft: GridDraft = serde_json::from_slice(&read(path, 1 << 20)?)?;
    if !matches!(draft.grid, 6 | 8 | 10 | 12 | 16) {
        return Err("Choose a supported grid size.".into());
    }
    content::resolve(root, &draft.track).map_err(|e| format!("Round 1: {e}"))?;
    let mut scratch = json!({"playback":{"indexes":{},"cars":{}}});
    let field = grid::solve(root, &mut scratch, &draft.ai, draft.grid - 1, &draft.track, &draft.id)?;
    println!("{}", json!({"choices":field.picks}));
    Ok(())
}

pub fn edit(root: &Path, action: &str, args: &[String]) -> Result<()> {
    let [file, extra @ ..] = args else {
        return Err("Choose a page.".into());
    };
    if action == "author-course" && extra.is_empty() {
        content::resolve(root, file)?;
        return Ok(());
    }
    let path = std::path::absolute(file)?;
    if path.to_string_lossy().starts_with(r"\\") {
        return Err("Choose a local file.".into());
    }
    if matches!(action, "author-scan" | "author-adapt" | "author-copy" | "author-share") {
        return portable::run(root, action, &path, extra);
    }
    if action == "author-grid" && extra.is_empty() {
        return preview_grid(root, &path);
    }
    if action == "author-read" {
        return open(root, &path);
    }
    let draft: Draft = serde_json::from_slice(&read(&path, 1 << 20)?)?;
    let source = draft.source()?;
    if action == "author-archive" {
        println!("{}", change(root, &draft, None)?);
        return Ok(());
    }
    let mut result = source.compile(root)?;
    let answer = match (action, extra) {
        ("author-check", []) | ("author-refine", [_]) => {
            if let [id] = extra {
                if !result.preview["breakdown"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["key"] == *id && r["tunable"] == true))
                {
                    return Err("Choose a fitted Racing Hard event.".into());
                }
                source.build(root, Some(id))?;
                result = source.compile(root)?;
            }
            let warning = validate(root, &result).err().map(|e| e.to_string());
            json!({"pack":result.preview,"warning":warning})
        }
        ("author-save", []) => {
            validate(root, &result)?;
            change(root, &draft, Some(&source))?
        }
        ("author-export", [folder]) => {
            let dir = std::path::absolute(folder)?;
            guard(&dir)?;
            if dir.to_string_lossy().starts_with(r"\\")
                || !dir.is_dir()
                || dir.canonicalize()?.starts_with(root.canonicalize()?)
            {
                return Err("Choose a sharing folder outside the game.".into());
            }
            let dest = dir.join(&source.key);
            absent(&dest)?;
            source.store(&dir)?;
            json!({"path":dest})
        }
        _ => return Err("Unknown editor request.".into()),
    };
    println!("{answer}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_preserves_layered_events_and_rejects_unknowns() {
        let files = BTreeMap::from([
            (
                "page.yaml".into(),
                include_str!("../../manager/Samples/championships/page.yaml").to_owned(),
            ),
            (
                "01-hills-cup.yaml".into(),
                include_str!("../../manager/Samples/championships/01-hills-cup.yaml").to_owned(),
            ),
            (
                "02-paddock-run.yaml".into(),
                include_str!("../../manager/Samples/championships/02-paddock-run.yaml").to_owned(),
            ),
            (
                "03-champions-cup.yaml".into(),
                include_str!("../../manager/Samples/championships/03-champions-cup.yaml").to_owned(),
            ),
        ]);
        let mut draft = Draft {
            key: "championships".into(),
            title: "Cup Weekend".into(),
            events: assets::leagues::standalone_values(&files).unwrap(),
            page: true,
            revision: None,
        };
        let parse = |files| assets::leagues::standalone::<grid::Options>(files, &EventWords::default());
        let before = parse(files).unwrap();
        let after = parse(draft.source().unwrap().plain().unwrap()).unwrap();
        assert_eq!(before.len(), after.len());
        for ((a, b), (c, d)) in before.iter().zip(&after) {
            assert_eq!(a, c);
            assert_eq!(serde_json::to_value(b).unwrap(), serde_json::to_value(d).unwrap());
        }
        draft.events[0]["retail"]["ai"]["unknown"] = json!(true);
        assert!(parse(draft.source().unwrap().plain().unwrap()).is_err());
    }

    #[test]
    fn reject_unsafe_editor_names() {
        for bad in [
            "..",
            ".versions",
            "a/b",
            "a\\b",
            "C:temp",
            "con.yaml",
            "LPT1",
            "GT99LAB",
            "abc.",
        ] {
            assert!(leaf(bad).is_err());
        }
        assert!(leaf("weekend-league").is_ok());
    }
}
