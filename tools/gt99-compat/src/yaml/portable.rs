//! A variant may change explicit content references and its own identity.
//! It never accepts an edited rules document or a compiled field from the UI.
use super::*;
use serde::Serialize;

#[derive(Serialize)]
struct Reference {
    path: String,
    event: String,
    role: String,
    kind: String,
    id: String,
    kit: Option<String>,
    issue: Option<String>,
    context: String,
    hints: Vec<Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    revision: String,
    seed: String,
    title: String,
    edits: BTreeMap<String, String>,
    approved: Option<String>,
}
#[derive(Deserialize)]
struct Groups {
    track: Vec<Vec<String>>,
    car: Vec<Vec<String>>,
}

fn class(id: &str) -> String {
    measurements::db()
        .ok()
        .and_then(|d| d.models.get(id))
        .map(|m| {
            format!(
                "{} / {}{}",
                m.class,
                m.style,
                if m.body.is_some() { " / RM base" } else { "" }
            )
        })
        .unwrap_or_else(|| "class unverified".into())
}
fn series_list(m: &Value, path: &str) -> Vec<String> {
    m.pointer(path)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn scan(root: &Path, draft: &Draft, advice: bool) -> Result<(Vec<Reference>, Vec<String>)> {
    content::career(root)?;
    let db = measurements::db()?;
    let groups: Groups = serde_json::from_str(include_str!("groups.json"))?;
    let mut classes = BTreeMap::new();
    let mut games = Vec::new();
    for game in ["gt1", "gt2", "gt3", "gt4"] {
        if let Ok(installed) = content::classes(root, game) {
            classes.extend(installed);
            games.push(game.to_owned());
        }
    }
    let mut refs = Vec::new();
    let mut cache = BTreeMap::<(String, String, bool), Option<String>>::new();
    for (index, m) in draft.events.iter().enumerate() {
        let grid = m["opponents"]["grid"].as_u64().unwrap_or(6) as usize;
        let ai = &m["retail"]["ai"];
        let pool = if !ai.is_null() && (!ai["cars"].is_null() || !ai["pins"].is_null()) {
            Some(grid::alternatives(
                root,
                serde_json::from_value(ai.clone())?,
                grid - 1,
                &classes,
            )?)
        } else {
            None
        };
        let scope = series_list(m, "/retail/ai/games");
        let allow = series_list(m, "/retail/ai/cars");
        let mut add = |path: String, role: String, kind: &str, kit: Option<String>| -> Result<()> {
            if refs.len() >= 512 {
                return Err("Review at most 512 explicit content references per page.".into());
            }
            let id = m
                .pointer(&path)
                .and_then(Value::as_str)
                .ok_or("Missing or invalid content ID.")?;
            let is_ai = matches!(kind, "pin" | "rival");
            let track = kind == "track";
            let title = kind == "title";
            let needs_rm = kind == "rm" || is_ai && ai["class"] == "rm";
            let verify = || -> Result<()> {
                if let Some((game, _)) = id.split_once('-')
                    && matches!(game, "gt1" | "gt2" | "gt3" | "gt4")
                    && !root
                        .join("content")
                        .join(game)
                        .join(game)
                        .join("index.ovi")
                        .try_exists()?
                {
                    return Err(format!(
                        "{} is not installed. Choose an alternative or install the title.",
                        game.to_uppercase()
                    )
                    .into());
                }
                if title {
                    if !games.iter().any(|s| s == id) {
                        return Err(format!("{} is absent or could not be verified.", id.to_uppercase()).into());
                    }
                } else if track {
                    content::resolve(root, id)?;
                } else {
                    content::car(root, id)?;
                    if is_ai || kind == "exception" || kind == "rm" {
                        db.verify(root, id, None)?;
                        if needs_rm {
                            let body = db
                                .models
                                .get(id)
                                .and_then(|m| m.body.as_ref())
                                .ok_or("Requires a verified RM base.")?;
                            db.verify(root, body, Some(id))?;
                        }
                    }
                }
                Ok(())
            };
            let mut issue = cache
                .entry((kind.into(), id.into(), needs_rm))
                .or_insert_with(|| verify().err().map(|e| e.to_string()))
                .clone();
            if issue.is_none() && is_ai {
                let pool = pool.as_ref().ok_or("Missing fitted field.")?;
                if !scope.is_empty() && !scope.iter().any(|g| id.split('-').next() == Some(g)) {
                    issue = Some("Outside the opponent title filter.".into());
                } else if kind == "pin" && !allow.is_empty() && !allow.iter().any(|c| c == id) {
                    issue = Some("Outside the opponent car list.".into());
                } else if kind == "pin" && !pool.bases.contains(id) {
                    issue = Some("No measured build meets this class, tyre and limit combination.".into());
                } else if let Some(k) = &kit
                    && !pool.kits.contains(&(id.into(), k.clone()))
                {
                    issue = Some(
                        "Exact kit unavailable for this variant. Select a replacement or explicitly release the kit."
                            .into(),
                    );
                }
            }
            let mut hints = Vec::new();
            if advice && !title {
                let catalog = if track { &groups.track } else { &groups.car };
                let mut seen = BTreeSet::from([id.to_owned()]);
                for other in catalog.iter().filter(|g| g.iter().any(|key| key == id)).flatten() {
                    if seen.insert(other.clone()) {
                        hints.push(json!({"id":other,"why":"Related Studio name group · compare variant"}));
                    }
                }
                if track {
                    for other in content::alternatives(root, id)? {
                        if seen.insert(other.clone()) {
                            hints.push(json!({"id":other,"why":"Stock fallback · layout may differ"}));
                        }
                    }
                }
                if is_ai {
                    if let Some(pool) = &pool {
                        hints.splice(0..0, pool.ranked.clone());
                    }
                }
            }
            let context = if title {
                "Maps the opponent title filter. Repeated target titles merge once.".into()
            } else if track {
                "Compare layout, surface, length and direction. Lap count stays fixed.".into()
            } else if is_ai {
                format!(
                    "{} · {} · PS {} · kg {} · tyres {}. Suggestions precede game, body and car filters.",
                    class(id),
                    ai["class"].as_str().unwrap_or("base"),
                    ai["ps"],
                    ai["kg"],
                    ai["tires_exact"]
                        .as_str()
                        .or(ai["tires_max"].as_str())
                        .unwrap_or("as measured")
                )
            } else {
                format!(
                    "{} · compare model and variant. Entry eligibility still depends on the actual garage setup.",
                    class(id)
                )
            };
            refs.push(Reference {
                path: format!("/{index}{path}"),
                event: format!("{:02}  {}", index + 1, m["name"].as_str().unwrap_or_default()),
                role,
                kind: kind.into(),
                id: id.into(),
                kit,
                issue,
                context,
                hints,
            });
            Ok(())
        };
        for (i, r) in m["races"].as_array().ok_or("Missing rounds.")?.iter().enumerate() {
            if r["courses"].as_array().map(Vec::len) != Some(1)
                || r.get("laps").is_none()
                || r.get("stand_in_laps").is_some()
            {
                return Err("Adaptation requires one circuit per round with a lap count.".into());
            }
            add(
                format!("/races/{i}/courses/0"),
                format!("Round {} circuit", i + 1),
                "track",
                None,
            )?;
        }
        for (path, label, kind) in [
            ("/prize/cars", "Prize", "prize"),
            (
                "/entry/cars",
                "Player car",
                if m["entry"]["tuning"] == "racing_modification" {
                    "rm"
                } else {
                    "entry"
                },
            ),
            ("/retail/body/add", "Player include", "exception"),
            ("/retail/body/remove", "Player exclude", "exception"),
            ("/retail/ai/games", "Rival game", "title"),
            ("/retail/ai/cars", "Rival car", "rival"),
            ("/retail/ai/body/add", "Rival include", "exception"),
            ("/retail/ai/body/remove", "Rival exclude", "exception"),
        ] {
            for i in 0..series_list(m, path).len() {
                add(format!("{path}/{i}"), format!("{label} {}", i + 1), kind, None)?;
            }
        }
        if let Some(pins) = ai["pins"].as_array() {
            for (i, pin) in pins.iter().enumerate() {
                add(
                    format!("/retail/ai/pins/{i}/car"),
                    format!("Pin slot {}", pin["slot"]),
                    "pin",
                    pin["kit"].as_str().map(str::to_owned),
                )?;
            }
        }
    }
    Ok((refs, games))
}

fn remap(draft: &mut Draft, req: &Request, refs: &[Reference]) -> Result<Vec<String>> {
    if req.seed.len() != 32 || !req.seed.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err("Invalid variant identity.".into());
    }
    if req.title.trim().is_empty() || req.title.eq_ignore_ascii_case(&draft.title) {
        return Err("Choose a distinct page name (up to 24 characters).".into());
    }
    if req.edits.is_empty() || req.edits.keys().any(|path| !refs.iter().any(|r| r.path == *path)) {
        return Err("Choose explicit replacements for the listed references.".into());
    }
    let mut doc = Value::Array(std::mem::take(&mut draft.events));
    let mut summary = vec![format!(
        "{} → {}. New event IDs and local unlock links. No previous results transfer.",
        draft.title, req.title
    )];
    for row in refs {
        let Some(choice) = req.edits.get(&row.path) else {
            if row.issue.is_some() {
                return Err(format!("{} · {}: choose a replacement for {}.", row.event, row.role, row.id).into());
            }
            continue;
        };
        if choice.is_empty() || choice.len() > 96 {
            return Err("Invalid replacement.".into());
        }
        let pin = row.kind == "pin";
        let mut change = choice.to_owned();
        if pin {
            let parent = row.path.strip_suffix("/car").ok_or("Bad pin location")?;
            let p = doc.pointer_mut(parent).ok_or("Missing pin")?;
            if choice == "@auto" {
                *p = Value::Null;
                change = "Automatic slot (remove pin)".into();
            } else {
                if choice == &row.id && row.kit.is_none() {
                    return Err("Choose a different model for this pin.".into());
                }
                p.as_object_mut().ok_or("Invalid pin")?.remove("kit");
                p["car"] = json!(choice);
                change.push_str(" · re-fit from local builds");
            }
        } else {
            if choice == &row.id || choice.starts_with('@') {
                return Err("Select a different installed item.".into());
            }
            *doc.pointer_mut(&row.path).ok_or("Missing reference")? = json!(choice);
        }
        let detail = if matches!(row.kind.as_str(), "title" | "track") {
            row.context.clone()
        } else {
            format!(
                "{} → {}",
                class(&row.id),
                if choice == "@auto" {
                    "Auto".into()
                } else {
                    class(choice)
                }
            )
        };
        summary.push(format!(
            "{} / {}    {}{} → {}    ({detail})",
            row.event,
            row.role,
            row.id,
            row.kit.as_ref().map(|s| format!(" [{s}]")).unwrap_or_default(),
            change
        ));
    }
    let mut keys = BTreeMap::new();
    for m in doc.as_array_mut().unwrap() {
        let old = m["id"].as_str().ok_or("Invalid key")?.to_owned();
        let new = format!(
            "gtl-event-variant-{}",
            &hex(format!("{}:{old}", req.seed).as_bytes())[..24]
        );
        if keys.insert(old.clone(), new.clone()).is_some() {
            return Err("Duplicate event ID.".into());
        }
        m["id"] = json!(new);
        if let Some(pins) = m.pointer_mut("/retail/ai/pins").and_then(Value::as_array_mut) {
            pins.retain(|p| !p.is_null());
        }
        if let Some(games) = m.pointer_mut("/retail/ai/games").and_then(Value::as_array_mut) {
            let mut seen = BTreeSet::new();
            let n = games.len();
            games.retain(|g| seen.insert(g.to_string()));
            if n != games.len() {
                summary.push(format!(
                    "{} · merged repeated title choices into {}",
                    m["name"], m["retail"]["ai"]["games"]
                ));
            }
        }
    }
    for m in doc.as_array_mut().unwrap() {
        for predicate in ["requires_win", "requires_finish"] {
            if let Some(v) = m.pointer_mut(&format!("/retail/{predicate}"))
                && !v.is_null()
            {
                let target = keys
                    .get(v.as_str().ok_or("Invalid prerequisite")?)
                    .ok_or("Prerequisite outside this page.")?;
                *v = json!(target);
            }
        }
    }
    draft.events = std::mem::take(doc.as_array_mut().unwrap());
    draft.key = format!("variant-{}", &req.seed[..20]);
    draft.title = req.title.clone();
    draft.page = true;
    Ok(summary)
}

pub fn run(root: &Path, action: &str, path: &Path, extra: &[String]) -> Result<()> {
    if !accepts(path) {
        return Err("Choose an event or page.yaml.".into());
    }
    let source = Source::load(path)?;
    let revision = source.digest();
    let mut draft = normalized(root, &source)?;
    let (rows, games) = scan(root, &draft, action == "author-scan")?;
    if action == "author-scan" {
        println!(
            "{}",
            json!({"revision":revision,"title":draft.title,"rows":rows,"games":games})
        );
        return Ok(());
    }
    let [request, rest @ ..] = extra else {
        return Err("Missing compatibility choices.".into());
    };
    let req: Request = serde_json::from_slice(&read(Path::new(request), 1 << 20)?)?;
    if req.revision != revision {
        return Err("The source changed. Reopen compatibility review.".into());
    }
    let summary = remap(&mut draft, &req, &rows)?;
    let candidate = draft.source()?;
    // Run the original compiler including the actual solver, verification of
    // base/body signatures, entry rules, title scope and local history.
    let out = candidate.compile(root)?;
    validate(root, &out)?;
    let (after, _) = scan(root, &draft, false)?;
    if let Some(bad) = after.iter().find(|r| r.issue.is_some()) {
        return Err(format!("{} / {}: {}", bad.event, bad.role, bad.issue.as_ref().unwrap()).into());
    }
    let token = out.token(candidate.digest().as_bytes());
    if action == "author-adapt" {
        println!("{}", json!({"token":token,"summary":summary,"pack":out.preview}));
        return Ok(());
    }
    if req.approved.as_ref() != Some(&token) || Source::load(path)?.digest() != revision {
        return Err("The source, installation or solved field changed. Review again.".into());
    }
    match (action, rest) {
        ("author-copy", []) => println!("{}", change(root, &draft, Some(&candidate))?),
        ("author-share", [dest]) => {
            let dir = std::path::absolute(dest)?;
            guard(&dir)?;
            if dir.to_string_lossy().starts_with(r"\\")
                || !dir.is_dir()
                || dir.canonicalize()?.starts_with(root.canonicalize()?)
                || dir
                    .canonicalize()?
                    .starts_with(path.parent().ok_or("Invalid source folder")?.canonicalize()?)
                    && source.page
            {
                return Err("Export outside the game and original page folder.".into());
            }
            let output = dir.join(&draft.key);
            absent(&output)?;
            candidate.store(&dir)?;
            println!("{}", json!({"path":output}));
        }
        _ => return Err("Unexpected compatibility operation.".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proposal(choice: &str) -> Result<Draft> {
        let mut draft = Draft {
            title: "Original".into(),
            key: "original".into(),
            revision: None,
            page: true,
            events: vec![
                json!({"id":"first","retail":{"ai":{"games":["gt1","gt2"],"pins":[{"slot":1,"car":"previous","kit":"specific"}],"kg":{"min":500,"max":1100}}}}),
                json!({"id":"second","retail":{"requires_win":"first"},"points":[6,3,1]}),
                json!({"id":"third","retail":{"requires_finish":"second"}}),
            ],
        };
        let row = |path: &str, kind: &str, id: &str| Reference {
            path: path.into(),
            kind: kind.into(),
            id: id.into(),
            kit: (kind == "pin").then(|| "specific".to_owned()),
            issue: Some("missing".into()),
            role: String::new(),
            event: String::new(),
            context: String::new(),
            hints: vec![],
        };
        let refs = [
            row("/0/retail/ai/games/0", "title", "gt1"),
            row("/0/retail/ai/pins/0/car", "pin", "previous"),
        ];
        let mut edits = BTreeMap::from([(refs[0].path.clone(), "gt2".into())]);
        if choice != "missing" {
            edits.insert(refs[1].path.clone(), choice.into());
        }
        if choice == "tamper" {
            edits.insert("/1/points/0".into(), "99".into());
        }
        let request = Request {
            revision: String::new(),
            seed: "1234567890abcdef1234567890abcdef".into(),
            title: "Adapted".into(),
            edits,
            approved: None,
        };
        remap(&mut draft, &request, &refs)?;
        Ok(draft)
    }

    #[test]
    fn variant_keys_are_stable_and_local() -> Result<()> {
        let draft = proposal("replacement")?;
        let events = &draft.events;
        assert_ne!(draft.key, "original");
        assert_ne!(events[0]["id"], "first");
        assert_ne!(events[0]["id"], events[1]["id"]);
        assert_eq!(events[1]["retail"]["requires_win"], events[0]["id"]);
        assert_eq!(events[2]["retail"]["requires_finish"], events[1]["id"]);
        assert_eq!(events[1]["points"], json!([6, 3, 1]));
        assert_eq!(proposal("replacement")?.events, *events);
        Ok(())
    }

    #[test]
    fn variant_changes_only_requested_content() -> Result<()> {
        let draft = proposal("replacement")?;
        let ai = &draft.events[0]["retail"]["ai"];
        assert_eq!(ai["pins"], json!([{"slot":1,"car":"replacement"}]));
        assert_eq!(ai["games"], json!(["gt2"]));
        assert_eq!(ai["kg"], json!({"min":500,"max":1100}));
        assert_eq!(proposal("@auto")?.events[0]["retail"]["ai"]["pins"], json!([]));
        assert!(proposal("missing").is_err());
        assert!(proposal("tamper").is_err());
        Ok(())
    }
}
