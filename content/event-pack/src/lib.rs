//! Shared Gate 1 envelope and sprint checks. Both backends use the native YAML compiler.
use ovol::format::sha256;
use ovol::models::records::league::{EventPlan, EventWords, Format, PACE};
use serde::Deserialize;

type Res<T> = Result<T, String>;

pub const PAGE: &str = "open/pages/01-sprints/page.yaml";
const VALUES: &str = "open/values.yaml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    id: String,
    version: String,
    author: String,
    requires: Requirements,
    files: Files,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirements {
    api: u32,
    titles: Vec<String>,
    capabilities: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Files {
    values: Option<String>,
    page: String,
    event: String,
}

pub fn hex(data: &[u8]) -> String {
    sha256(data).iter().map(|x| format!("{x:02x}")).collect()
}

pub fn slug(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.trim() == s && !s.chars().any(char::is_control)
}

pub fn native(bytes: &[u8], words: &EventWords) -> Res<(String, EventPlan)> {
    compile(modfile::pack::event_members(bytes)?, words)
}

pub fn compile(mut files: std::collections::BTreeMap<String, Vec<u8>>, words: &EventWords) -> Res<(String, EventPlan)> {
    let metadata = files
        .remove("manifest.json")
        .ok_or("missing manifest.json (install v1 mods in Library)")?;
    let m: Manifest = serde_json::from_slice(&metadata).map_err(|e| format!("manifest.json: {e}"))?;
    if m.format != "gtl-mod/2" || m.requires.api != 1 || m.requires.capabilities != ["events.sprint/1"] {
        return Err("expected gtl-mod/2, API 1 and events.sprint/1 only".into());
    }
    if m.requires.titles != ["gt2"] {
        return Err("this sprint adapter requires exactly gt2".into());
    }
    if !m.id.contains('.')
        || !m.id.split('.').all(slug)
        || m.id.len() > 80
        || m.id.starts_with("legacy.")
        || !label(&m.author)
        || m.version.split('.').count() != 3
        || !m
            .version
            .split('.')
            .all(|v| v.parse::<u32>().is_ok_and(|n| n.to_string() == v))
    {
        return Err("invalid package namespace, release version or author".into());
    }
    let f = m.files;
    if f.page != PAGE || f.values.as_deref().is_some_and(|s| s != VALUES) {
        return Err("invalid Open league payload paths".into());
    }
    let stem = f
        .event
        .strip_prefix("open/pages/01-sprints/01-")
        .and_then(|s| s.strip_suffix(".yaml"))
        .filter(|s| slug(s) && s.len() <= 38)
        .ok_or("expected open/pages/01-sprints/01-<key>.yaml")?;
    let mut take = |path: &str| -> Res<String> {
        let b = files.remove(path).ok_or_else(|| format!("missing {path}"))?;
        String::from_utf8(b).map_err(|_| format!("{path}: expected UTF-8"))
    };
    let values = f.values.as_deref().map(&mut take).transpose()?;
    let page = take(PAGE)?;
    let event = take(&f.event)?;
    if !files.is_empty() {
        return Err("undeclared archive member".into());
    }
    let mut p = assets::leagues::open_sprint(values, page, stem, event, words)?;
    // Validate the native filename/ID pair before giving the event its permanent runtime code.
    let key = format!("{}/{stem}", m.id);
    p.event.id = format!("gtl-event-m-{}", &hex(key.as_bytes())[..32]);
    Ok((m.id, p))
}

pub fn check(p: &EventPlan) -> Res<&str> {
    if !p.event.rules.is_empty() {
        return Err("Preview archives support open entry only".into());
    }
    let course = sprint(p)?;
    if !course.starts_with("gt2-") || p.prizes.iter().any(|id| !id.starts_with("gt2-")) {
        return Err("Preview archives require GT2 content.".into());
    }
    Ok(course)
}

/// Shared shape checks. Callers must validate every entry rule against their backend.
pub fn sprint(p: &EventPlan) -> Res<&str> {
    let e = &p.event;
    if p.league != "open"
        || p.format != Format::Single
        || p.rounds.len() != 1
        || p.prizes.len() > 1
        || !p.needs.is_empty()
        || p.rivals_not.is_some()
        || !p.stock.is_empty()
    {
        return Err("only a single Open sprint with at most one prize car is supported".into());
    }
    let round = &p.rounds[0];
    if round.minutes.is_some() || round.courses.len() != 1 || round.courses[0].laps.is_some() {
        return Err("expected laps and one installed course without stand-ins".into());
    }
    if !e.group.as_deref().is_some_and(label)
        || !e.names.iter().all(|(_, s)| label(s))
        || e.rewards.credits_by_place.len() > 6
        || e.rewards.credits_by_place.iter().any(|n| *n > 9_999_999)
        || e.rewards.credits_by_place.windows(2).any(|w| w[0] < w[1])
    {
        return Err("invalid event or page name or payout table".into());
    }
    if !PACE.iter().all(|k| e.params.iter().any(|v| v.name == *k)) {
        return Err("specify opponents.pace_s to select the native field".into());
    }
    Ok(&round.courses[0].id)
}
