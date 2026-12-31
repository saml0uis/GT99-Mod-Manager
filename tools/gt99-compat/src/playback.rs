//! Translation of a validated, merged plan into the released Player's JSON contract.
//! Preserve rule order and slot byte order for the retail progress ledger.
use super::{Result, content, grid};
use event_pack::{check, hex, native};
use ovol::models::records::league::{APART, Complete, EventPlan, EventWords, LEVEL, PACE, PART_TIER};
use ovol::models::records::value::Value;
use serde_json::json;
use std::path::Path;

pub struct Export {
    pub summary: String,
    pub preview: serde_json::Value,
    pub file: String,
    pub data: Vec<u8>,
    pub ledger: String,
}

impl Export {
    // Consent binds both the archive and the installed content in the preview.
    pub fn token(&self, archive: &[u8]) -> String {
        hex(format!("{}:{}", hex(archive), hex(&self.data)).as_bytes())
    }

    // An earlier manager may have staged this very sprint before a GT2
    // installation changed. For removal only, reconstruct the old JSON with
    // just its old index digest. Require exact canonical bytes, unchanged
    // course, and the matching source archive (checked separately).
    pub fn stale(&self, previous: &[u8]) -> Result<bool> {
        if previous == self.data {
            return Ok(false);
        }
        let mut expected: serde_json::Value = serde_json::from_slice(&self.data)?;
        let old: serde_json::Value = serde_json::from_slice(previous)?;
        let Some(digest) = old["playback"]["indexes"]["gt2"].as_str() else {
            return Ok(false);
        };
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Ok(false);
        }
        expected["playback"]["indexes"]["gt2"] = json!(digest);
        expected["playback"]
            .as_object_mut()
            .ok_or("invalid playback")?
            .remove("sha256");
        expected["playback"]["sha256"] = json!(hex(&serde_json::to_vec(&expected)?));
        Ok(serde_json::to_vec_pretty(&expected)? == previous)
    }
}

pub fn export(root: &Path, archive: &[u8]) -> Result<Export> {
    let (owner, p) = native(archive, &EventWords::default())?;
    check(&p)?;
    if !p.prizes.is_empty() {
        return Err("Use a native YAML event for a prize car.".into());
    }
    compile(root, &owner, &[(p, grid::Options::default())], true)
}

pub fn compile(root: &Path, owner: &str, plans: &[(EventPlan, grid::Options)], preview: bool) -> Result<Export> {
    if plans.is_empty() || plans.len() > 12 {
        return Err("Choose one to twelve events per page.".into());
    }
    let page = plans[0].0.event.group.as_deref().ok_or("Missing page name")?;
    let (prefix, description) = if preview {
        ("m", format!("Derived from {owner}. Edit the source gtmod."))
    } else {
        ("y", "Managed YAML event. Edit the source in Events.".into())
    };
    let pack = format!("pack-{prefix}-{}", &hex(owner.as_bytes())[..32]);
    let mut payload = json!({
        "format":"gt99-pack/1","id":pack,"name":page,"author":"GT99 compatibility adapter",
        "description":description,"events":[],
        "playback":{"version":1,"target":"gt99-windows-0.9.3","indexes":{},"cars":{},"courses":{},"events":[]}
    });
    // Even an all-GT4 page uses the GT2 career in the retail Player.
    payload["playback"]["indexes"]["gt2"] = json!(content::career(root)?);
    let mut seen = std::collections::BTreeSet::new();
    let mut summary = Vec::new();
    let mut ledger = Vec::new();
    let mut rows = Vec::new();
    let mut picks = Vec::new();
    let mut earlier = std::collections::BTreeMap::new();
    if !preview && content::words(root)?.2.contains(&page.to_ascii_lowercase()) {
        return Err(format!("{page} is already a stock Open page. Choose another page name.").into());
    }
    for (plan, opt) in plans {
        if opt.requires_win.is_some() && opt.requires_finish.is_some() {
            return Err(format!("{}: choose requires_win or requires_finish, not both.", plan.event.id).into());
        }
        let prior = opt
            .requires_win
            .as_ref()
            .or(opt.requires_finish.as_ref())
            .map(|key| {
                let (code, rounds) = earlier
                    .get(key)
                    .ok_or_else(|| format!("{}: {key} must be an earlier event on this page.", plan.event.id))?;
                if *rounds != 1 || plan.rounds.len() != 1 || opt.requires_finish.is_some() {
                    payload["playback"]["version"] = json!(2);
                }
                Ok::<_, String>(code)
            })
            .transpose()?;
        let entry =
            add(root, plan, &mut payload, &pack, preview, opt, prior).map_err(|e| format!("{}: {e}", plan.event.id))?;
        let id = entry.display["id"].as_str().ok_or("Missing event ID")?;
        if !seen.insert(id.to_owned()) {
            return Err(format!("Duplicate event ID {id}").into());
        }
        earlier.insert(plan.event.id.clone(), (id.to_owned(), plan.rounds.len()));
        summary.push(entry.summary);
        ledger.push(entry.ledger);
        picks.push(entry.picks);
        rows.push(entry.display);
    }
    let checksum = hex(&serde_json::to_vec(&payload)?);
    payload["playback"]["sha256"] = json!(checksum);
    let mut display = rows[0].clone();
    let titles = payload["playback"]["indexes"]
        .as_object()
        .ok_or("Missing titles")?
        .keys()
        .map(|s| s.to_uppercase())
        .collect::<Vec<_>>()
        .join(" + ");
    display["required"] = json!(format!("{titles}   /   Verified"));
    display["details"] = json!(summary.join("\n\n"));
    display["breakdown"] = json!(
        plans
            .iter()
            .zip(&summary)
            .zip(&picks)
            .map(|(((p, o), text), slots)| json!({
                "name":p.event.names[0].1,"info":text,"key":p.event.id,"choices":slots,
                "tunable":o.ai.as_ref().is_some_and(grid::Ai::can_refine)
            }))
            .collect::<Vec<_>>()
    );
    display["count"] = json!(rows.len());
    if rows.len() > 1 {
        let fitted = plans.iter().filter(|(_, o)| o.ai.is_some()).count();
        let grids = if fitted == 1 { "grid" } else { "grids" };
        display["title"] = json!(format!("{} events   /   {fitted} fitted {grids}", rows.len()));
        display["description"] = json!(
            rows.iter()
                .map(|row| row["title"].as_str().unwrap_or_default())
                .collect::<Vec<_>>()
                .join("   ·   ")
        );
        display["info"] = json!("Open Details for circuits, laps, entry rules and prizes.");
    }
    Ok(Export {
        summary: summary.join("\n"),
        preview: display,
        file: format!("zz-{pack}.json"),
        data: serde_json::to_vec_pretty(&payload)?,
        ledger: ledger.join("\n"),
    })
}

struct Row {
    picks: Vec<serde_json::Value>,
    summary: String,
    ledger: String,
    display: serde_json::Value,
}

fn add_car(root: &Path, payload: &mut serde_json::Value, id: &str) -> Result<()> {
    let (index, hash) = content::car(root, id)?;
    payload["playback"]["indexes"][&id[..3]] = json!(index);
    payload["playback"]["cars"][id] = json!(hash);
    Ok(())
}

fn add(
    root: &Path,
    p: &EventPlan,
    payload: &mut serde_json::Value,
    pack: &str,
    preview: bool,
    opt: &grid::Options,
    prior: Option<&String>,
) -> Result<Row> {
    use ovol::models::records::league::{Format, Need};
    let e = &p.event;
    let page = e.group.as_deref().ok_or("missing page")?;
    let [(locale, name)] = e.names.as_slice() else {
        return Err("one event name required".into());
    };
    if locale != "en-US" || !page.is_ascii() || !name.is_ascii() || page.len() > 24 || name.len() > 48 {
        return Err("0.9.3 requires ASCII names (page <=24, event <=48)".into());
    }
    if !matches!(p.grid, 6 | 8 | 10 | 12 | 16) {
        return Err("Retail accepts 6, 8, 10, 12 or 16 starters.".into());
    }
    let series = match (p.format, p.rounds.len()) {
        (Format::Single, 1) => false,
        (Format::Series, 2..=10) => true,
        _ => return Err("Use one sprint, or format: series with 2–10 races.".into()),
    };
    if p.league != "open"
        || p.complete != Complete::AllWon
        || p.series != Default::default()
        || p.rivals_not.is_some()
        || !p.stock.is_empty()
        || p.needs.iter().any(|v| *v != Need::Prize)
    {
        return Err("Retail requires the default Open rules. Stock limits, rival exclusions, weather requirements and custom completion or series settings are unavailable.".into());
    }
    if p.prizes.len() > 1
        || p.prize_when
            .as_deref()
            .is_some_and(|v| v != if series { "series_win" } else { "win" })
    {
        return Err("Use one prize car awarded for the race or championship win.".into());
    }
    let points = &e.rewards.points_by_place;
    if !points.is_empty() {
        if !series
            || points.len() > p.grid as usize
            || points[0] == 0
            || points[0] > 999999
            || points.windows(2).any(|pair| pair[0] < pair[1])
        {
            return Err("Use a descending or equal championship table of up to one value per starter, first place 1–999999, minimum 0.".into());
        }
        payload["playback"]["version"] = json!(2);
    }
    let bonus = e.rewards.bonus;
    if series && !matches!(bonus, Some(1..=500000)) {
        return Err("A championship requires title_bonus between 1 and 500000 credits.".into());
    }
    let mut routes = Vec::new();
    let mut courses = Vec::new();
    for (i, r) in p.rounds.iter().enumerate() {
        if r.minutes.is_some() || !(1..=255).contains(&r.laps) || r.courses.len() != 1 || r.courses[0].laps.is_some() {
            return Err(format!(
                "Round {} needs one installed circuit and 1–255 laps, without stand-ins.",
                i + 1
            )
            .into());
        }
        let track = &r.courses[0].id;
        let route = content::resolve(root, track).map_err(|e| format!("Round {}: {e}", i + 1))?;
        payload["playback"]["indexes"][&track[..3]] = json!(route.index);
        payload["playback"]["courses"][track] = json!(route.hash);
        routes.push(json!({"laps":r.laps,"track":track}));
        courses.push(format!(
            "{} ({track})   ·   {} lap{}",
            route.name,
            r.laps,
            if r.laps == 1 { "" } else { "s" }
        ));
    }
    let pays = &e.rewards.credits_by_place;
    if pays.len() != 6 || pays.iter().any(|&n| n > 500_000) {
        return Err("0.9.3 requires six payouts, 0..500000 Cr. each".into());
    }
    let param = |key: &str| e.params.iter().find(|p| p.name == key).map(|p| &p.value);
    let Some(Value::Text(level)) = param(LEVEL) else {
        return Err("explicit AI level required".into());
    };
    if param(APART) != Some(&Value::Int(1)) {
        return Err("Retail requires apart: true. Remove apart: false.".into());
    }
    if e.params
        .iter()
        .any(|v| ![LEVEL, APART, PACE[0], PACE[1], PART_TIER].contains(&v.name.as_str()))
    {
        return Err("unmapped opponent parameter".into());
    }
    let seconds = |key| -> Result<f64> {
        match param(key) {
            Some(Value::Int(ms)) if (1000..=999000).contains(ms) && ms % 10 == 0 => Ok(*ms as f64 / 1000.),
            _ => Err("pace must be 1..999 seconds with at most two decimals".into()),
        }
    };
    let pace = [seconds(PACE[0])?, seconds(PACE[1])?];
    if pace[0] >= pace[1] {
        return Err("pace endpoints must be distinct".into());
    }
    let tier = match param(PART_TIER) {
        // An unlicensed native sprint defaults to Tier::One (license 0).
        // The Player interprets an absent part-tier as credit-only instead.
        None => 0,
        Some(Value::Int(n @ 0..=5)) => *n,
        _ => return Err("unsupported part tier".into()),
    };
    if opt.credits_only && (param(PART_TIER).is_some() || !p.prizes.is_empty()) {
        return Err("credits_only cannot be combined with a prize car or part_tier, including page defaults.".into());
    }
    let id = if preview {
        retail_id(&e.id)?
    } else {
        format!("gtl-event-custom-y-{}", &hex(e.id.as_bytes())[..28])
    };
    let mut player = json!({});
    let mut rules = Vec::new();
    let mut definition = String::new();
    let mut entry = Vec::new();
    if let Some(prev) = prior {
        // Retail compares saved final place to an inclusive maximum.
        let limit = if opt.requires_finish.is_some() { 16 } else { 1 };
        definition.push_str(&format!("rule\trequires_win\t{prev}\nrule\trequires_place\t{limit}\n"));
        entry.push(if let Some(id) = &opt.requires_finish {
            format!("Finish {id} first (any standing)")
        } else {
            format!("Win {} first", opt.requires_win.as_deref().unwrap_or_default())
        });
    }
    if let Some(tyre) = &opt.tires_exact {
        if e.rules.iter().any(|r| r.name == "tires_max" || r.name == "tires") {
            return Err("Choose exact player tyres or a tyre cap.".into());
        }
        let code = (grid::grade(tyre)? + 1).to_string();
        player["tires_exact"] = json!(tyre);
        rules.push(json!({"key":"tyres_fitted","values":[code]}));
        definition.push_str(&format!("rule\ttyres_fitted\t{code}\n"));
        entry.push(format!("Player tyres = {tyre}"));
    }
    let rm = e
        .rules
        .iter()
        .any(|r| r.name == "tuning" && r.value == Value::Text("racing_modification".into()));
    if rm {
        if e.rules.iter().any(|r| r.name == "car_kind") {
            return Err("RM entry requires a converted base. Remove car_kind.".into());
        }
        definition.push_str("rule\trm_converted\t1\n");
        rules.push(json!({"key":"rm_converted","values":["1"]}));
    }
    let mut all = e
        .rules
        .iter()
        .map(|v| (v.name.as_str(), v.value.clone()))
        .collect::<Vec<_>>();
    if let Some(body) = &opt.body {
        if all.iter().any(|r| r.0 == "cars") {
            return Err("Use either a body filter or an explicit player car list.".into());
        }
        let db = super::measurements::db()?;
        let ids = body
            .selected(root, db)?
            .into_iter()
            .filter(|id| !rm || db.models[id].body.is_some())
            .map(Value::Text)
            .collect();
        all.push(("cars", Value::List(ids)));
    }
    if rm && !all.iter().any(|r| r.0 == "cars") {
        let ids = super::measurements::db()?
            .models
            .iter()
            .filter(|(id, m)| {
                m.body.is_some()
                    && root
                        .join("content")
                        .join(&id[..3])
                        .join(&id[..3])
                        .join("index.ovi")
                        .is_file()
            })
            .map(|(id, _)| Value::Text(id.clone()))
            .collect::<Vec<_>>();
        all.push(("cars", Value::List(ids)));
    }
    for (key, value) in &all {
        let key = *key;
        let (value, values) = match (key, value) {
            (
                "power_min" | "power_max" | "weight_min_kg" | "weight_max_kg" | "length_max_mm" | "year_min"
                | "year_max",
                Value::Int(n @ 1..=99_999),
            ) => (json!(n), vec![n.to_string()]),
            ("car_kind", Value::Text(v)) if matches!(v.as_str(), "road" | "race") => (json!(v), vec![v.clone()]),
            ("drivetrain", Value::Text(v)) if matches!(v.as_str(), "FF" | "FR" | "MR" | "4WD") => {
                (json!(v), vec![v.clone()])
            }
            ("aspiration", Value::Text(v)) if matches!(v.as_str(), "na" | "turbo") => (json!(v), vec![v.clone()]),
            ("tuning", Value::Text(v)) if v == "none" || v == "racing_modification" => (json!(v), vec![v.clone()]),
            ("tires_max", Value::Text(v)) if matches!(v.as_str(), "normal" | "sports") => (json!(v), vec![v.clone()]),
            ("tags" | "not_tags" | "countries", Value::List(items)) if !items.is_empty() => {
                let (words, countries, _) = content::words(root)?;
                let mut values = Vec::new();
                for v in items {
                    let Value::Text(s) = v else {
                        return Err("Expected a list of text identifiers.".into());
                    };
                    let known = if key == "countries" {
                        countries.contains(s)
                    } else {
                        words.tag_words(&[s]).is_some()
                    };
                    if !known || values.contains(s) {
                        return Err(format!("Unknown or duplicate retail {key} value: {s}").into());
                    }
                    if key == "not_tags"
                        && all.iter().any(|(k, v)| {
                            *k == "tags" && matches!(v,Value::List(list) if list.contains(&Value::Text(s.clone())))
                        })
                    {
                        return Err(format!("Conflicting tag {s}").into());
                    }
                    values.push(s.clone());
                }
                (json!(values), values)
            }
            ("cars", Value::List(items)) if !items.is_empty() => {
                let mut ids = Vec::new();
                for v in items {
                    let Value::Text(car) = v else {
                        return Err("Expected car IDs".into());
                    };
                    if ids.contains(car) {
                        return Err(format!("Duplicate car {car}").into());
                    }
                    if rm {
                        grid::rm_base(root, payload, car)?
                    } else if opt.body.is_some() {
                        grid::dependency(root, payload, super::measurements::db()?, car, None)?;
                    } else {
                        add_car(root, payload, car)?;
                    }
                    ids.push(car.clone());
                }
                (json!(ids), ids)
            }
            _ => return Err(format!("Unsupported retail entry rule {key}. Check the YAML reference.").into()),
        };
        player[key] = value;
        rules.push(json!({"key":key,"values":values}));
        definition.push_str(&format!("rule\t{key}\t{}\n", values.join("\t")));
        entry.push(format!("{key} = {}", values.join(", ")));
    }
    let prize = p.prizes.first();
    if let Some(car) = prize {
        add_car(root, payload, car)?;
    }
    let field = opt
        .ai
        .as_ref()
        .map(|ai| {
            grid::solve(
                root,
                payload,
                ai,
                p.grid as usize - 1,
                &p.rounds[0].courses[0].id,
                &e.id,
            )
        })
        .transpose()?;
    let mode = if field.is_some() { "fitted" } else { "native" };
    let mut event = json!({
        "id":id,"name":name,"player":player,"ai":{"override":field.is_some()},
        "grid":p.grid,"level":level,"pace":pace,"rounds":routes,"pays":pays,"prize":prize
    });
    if !opt.credits_only {
        event["part_tier"] = json!(tier);
    }
    if let Some(v) = prior {
        let key = if opt.requires_finish.is_some() {
            "requires_finish"
        } else {
            "requires_win"
        };
        event[key] = json!(v)
    }
    if let Some(v) = bonus {
        event["bonus"] = json!(v)
    }
    // Match the exact numeric tokens and row order in the Player progress ledger.
    let times = &event["pace"];
    let credits = pays.iter().map(u32::to_string).collect::<Vec<_>>().join("\t");
    if !opt.credits_only {
        definition.push_str(&format!("part-tier\t{tier}\n"));
    }
    definition.push_str(&format!(
        "grid\t{}\nlevel\t{level}\napart\npace\t{}\t{}",
        p.grid, times[0], times[1]
    ));
    for r in &p.rounds {
        definition.push_str(&format!("\nrace\t{}\t{}", r.laps, r.courses[0].id))
    }
    definition.push_str(&format!("\npays\t{credits}"));
    if let Some(v) = bonus {
        definition.push_str(&format!("\ntitle\t{v}"))
    }
    let scoring = if !points.is_empty() {
        event["points"] = json!(points);
        definition.push_str("\npnts");
        for score in points {
            definition.push_str(&format!("\t{score}"));
        }
        format!("\nPoints {points:?}  •  Other places and DNF score zero")
    } else if series {
        "\nGT99 points [8, 6, 4, 3, 2, 1]".to_owned()
    } else {
        String::new()
    };
    if let Some(car) = prize {
        definition.push_str(&format!("\nprize\t{car}"))
    }
    definition.push_str(&format!("\nfield\t{id}\t{mode}"));
    if let Some(f) = &field {
        definition.push_str(&f.records)
    }
    payload["events"]
        .as_array_mut()
        .ok_or("Missing event list")?
        .push(event);
    payload["playback"]["events"]
        .as_array_mut()
        .ok_or("Missing playback list")?
        .push(
            json!({"id":id,"rules":rules,"mode":mode,"slots":field.as_ref().map(|f|f.slots.as_slice()).unwrap_or(&[])}),
        );
    let course_name = if series {
        format!("{} rounds", courses.len())
    } else {
        courses[0].split(" (").next().unwrap_or_default().into()
    };
    let course_list = courses.join("\n");
    let field_text = field
        .as_ref()
        .map(|f| f.details.as_str())
        .unwrap_or("Game-selected rivals");
    let length = if series {
        format!("{} Cr. title", bonus.unwrap_or_default())
    } else {
        format!(
            "{} lap{}",
            p.rounds[0].laps,
            if p.rounds[0].laps == 1 { "" } else { "s" }
        )
    };
    let grid = p.grid;
    let limits = if entry.is_empty() {
        "Open entry".into()
    } else {
        entry.join(", ")
    };
    let parts = if opt.credits_only {
        String::new()
    } else {
        format!(", part tier {tier}")
    };
    let reward = prize.map(|s| format!(" + {s}")).unwrap_or_default();
    Ok(Row {
        picks: field.as_ref().map(|f| f.picks.clone()).unwrap_or_default(),
        summary: format!(
            "{name}\n{course_list}\n{grid} starters, {mode} AI {level}, {pace:?} s\n{limits}\n{pays:?} Cr.{reward}{parts}   ·   {length}{scoring}\n{field_text}\n{}  →  {id}",
            e.id
        ),
        ledger: format!("{id} {pack} {}", hex(definition.as_bytes())),
        display: json!({"name":page,"title":name,"description":format!("{course_name}   ·   {length}   ·   {grid} starters"),
            "info":format!("{mode} AI {}   ·   {}–{} s   ·   {} Cr. for first{reward}\n{limits}",level.to_uppercase(),pace[0],pace[1],pays[0]),
            "id":id}),
    })
}

/// Player accepts up to 64 bytes. Career EventCode accepts only 48.
/// Keep m- and the first 112 bits of the shared package/key digest.
fn retail_id(native: &str) -> Result<String> {
    let key = native.strip_prefix("gtl-event-m-").ok_or("invalid native ID")?;
    Ok(format!("gtl-event-custom-m-{}", key.get(..28).ok_or("bad event key")?))
}

#[test]
fn fits_retail_career_code() {
    let id = retail_id("gtl-event-m-256d5889ee1191dc7b742fd2dbf5af7a").unwrap();
    assert_eq!(id, "gtl-event-custom-m-256d5889ee1191dc7b742fd2dbf5");
    assert!(id.len() <= 48);
}
