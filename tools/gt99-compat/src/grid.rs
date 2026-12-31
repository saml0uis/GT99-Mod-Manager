use serde::Deserialize;
#[derive(Deserialize, Default, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default)]
    pub credits_only: bool,
    pub body: Option<Body>,
    pub requires_win: Option<String>,
    pub requires_finish: Option<String>,
    pub tires_exact: Option<String>,
    pub ai: Option<Ai>,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ai {
    pub body: Option<Body>,
    #[serde(skip)]
    pub refine: bool,
    pub ps: Option<Range>,
    pub kg: Option<Range>,
    pub class: Option<String>,
    pub games: Option<Vec<String>>,
    pub cars: Option<Vec<String>>,
    pub tires_exact: Option<String>,
    pub tires_max: Option<String>,
    #[serde(default)]
    pub allow_duplicates: bool,
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default)]
    pub seed: u32,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    min: u32,
    target: u32,
    max: u32,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    slot: usize,
    car: String,
    kit: Option<String>,
}

use super::{Result, content, measurements};
use event_pack::hex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const GRADES: [&str; 6] = ["normal", "sports", "hard", "medium", "soft", "super_soft"];
const TIRES: [&str; 6] = [
    "",
    "CT-TSP-2A0-2-J",
    "CT-THD-2B0-2-A",
    "CT-TMD-0-2-P",
    "CT-TSF-4N0-2-A",
    "CT-TSS-0-2-9",
];
pub fn grade(s: &str) -> Result<usize> {
    GRADES
        .iter()
        .position(|v| *v == s)
        .ok_or_else(|| format!("Unknown tyre {s}. Choose {}.", GRADES.join(", ")).into())
}
fn tire(s: &str) -> Option<usize> {
    let code = s.split('-').nth(1)?;
    TIRES.iter().position(|p| p.split('-').nth(1) == Some(code))
}
impl Range {
    fn score(&self, v: u32) -> Option<f64> {
        if !(self.min..=self.max).contains(&v) {
            return None;
        }
        Some(((v as f64 - self.target as f64) / ((self.max - self.min) as f64 / 2.).max(1.)).powi(2))
    }
}
struct Choice<'a> {
    id: &'a str,
    body: &'a str,
    kit: String,
    parts: Vec<String>,
    ps: u32,
    kg: u32,
    aero: [u32; 2],
    grade: usize,
    conversion: [u16; 3],
    score: f64,
    tie: String,
}

fn check_list(name: &str, values: &Option<Vec<String>>) -> Result<()> {
    if let Some(list) = values
        && (list.is_empty() || list.iter().collect::<BTreeSet<_>>().len() != list.len())
    {
        return Err(format!("{name} needs a nonempty list without duplicates.").into());
    }
    Ok(())
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    style: String,
    #[serde(default)]
    add: BTreeSet<String>,
    #[serde(default)]
    remove: BTreeSet<String>,
}
impl Body {
    pub fn selected(&self, root: &Path, db: &measurements::Db) -> Result<BTreeSet<String>> {
        if self.style.is_empty() || !db.models.values().any(|m| m.style == self.style) {
            return Err(format!("Unknown body style '{}'. See Find IDs.", self.style).into());
        }
        if !self.add.is_disjoint(&self.remove) {
            return Err("A body exception cannot be both added and removed.".into());
        }
        let mut installed = BTreeSet::new();
        for g in ["gt1", "gt2", "gt3", "gt4"] {
            if root.join("content").join(g).join(g).join("index.ovi").is_file() {
                installed.extend(content::classes(root, g)?.into_keys())
            }
        }
        for id in self.add.iter().chain(&self.remove) {
            if !installed.contains(id) || !db.models.contains_key(id) {
                return Err(format!("Unknown installed body exception {id}").into());
            }
        }
        let ids = installed
            .into_iter()
            .filter(|id| {
                (self.add.contains(id) || db.models.get(id).is_some_and(|m| m.style == self.style))
                    && !self.remove.contains(id)
            })
            .collect::<BTreeSet<_>>();
        if ids.is_empty() {
            return Err(format!("No installed {} models match this body filter.", self.style).into());
        }
        Ok(ids)
    }
}

impl Ai {
    // Project combinations only to choose a small batch to measure. No
    // projection can ever be returned as a legal AI build.
    fn proposals(&self, db: &measurements::Db, classes: &BTreeMap<String, u8>) -> Vec<(String, Vec<(usize, usize)>)> {
        let mut ranked = Vec::new();
        for (id, m) in &db.models {
            if !classes.contains_key(id) || self.cars.as_ref().is_some_and(|v| !v.contains(id)) {
                continue;
            }
            let Some(rm) = [false, true]
                .into_iter()
                .find(|&r| (!r || m.body.is_some()) && self.legal(&m.class, r, m.body.is_some()))
            else {
                continue;
            };
            let Some(&[_, _, _, base, ..]) = m.matrix.iter().find(|v| v[0] == 0 && v[1] == 0) else {
                continue;
            };
            let mut best = f64::INFINITY;
            let mut known = BTreeSet::new();
            let mut masses = Vec::new();
            let mut motors = Vec::new();
            for &[a, b, p, w, ..] in &m.matrix {
                known.insert((a, b));
                if a == 0 && b != 0 {
                    motors.push((b, p, w));
                }
                if (m.masses[a as usize].0 != 0) != rm {
                    continue;
                }
                if let Some(score) = self.score(p, w) {
                    best = best.min(score)
                }
                if b == 0 && a != 0 {
                    masses.push((a, w))
                }
            }
            let mut options = Vec::new();
            for &(a, kg) in &masses {
                for &(b, p, w) in &motors {
                    if known.contains(&(a, b)) {
                        continue;
                    }
                    let Some(e) = (kg + w).checked_sub(base) else { continue };
                    let low = [e.saturating_sub(1), e, e + 1]
                        .into_iter()
                        .filter_map(|w| self.score(p, w))
                        .fold(f64::INFINITY, f64::min);
                    if low < best {
                        options.push((low, self.score(p, e).unwrap_or(f64::INFINITY), a as usize, b as usize))
                    }
                }
            }
            if !options.is_empty() {
                options.sort_by(|a, b| a.partial_cmp(b).unwrap());
                ranked.push((
                    best.is_finite(),
                    options[0].0,
                    id.clone(),
                    options
                        .into_iter()
                        .take(3)
                        .map(|(_, _, a, b)| (a, b))
                        .collect::<Vec<_>>(),
                ));
            }
        }
        ranked.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ranked.into_iter().map(|(_, _, id, items)| (id, items)).collect()
    }

    pub fn can_refine(&self) -> bool {
        self.tires_max.is_none() && self.tires_exact.as_deref().unwrap_or("hard") == "hard"
    }
    fn validate(&self, count: usize) -> Result<()> {
        if self.kg.is_none() && self.ps.is_none() {
            return Err("A fitted field needs ps, kg or both. Remove retail.ai for native selection.".into());
        }
        for (u, v) in [("ps", &self.ps), ("kg", &self.kg)] {
            if let Some(r) = v
                && (r.min == 0 || r.max > 99999 || r.min > r.target || r.target > r.max)
            {
                return Err(format!("ai.{u} must have 1 ≤ min ≤ target ≤ max ≤ 99999.").into());
            }
        }
        check_list("ai.games", &self.games)?;
        check_list("ai.cars", &self.cars)?;
        if !matches!(
            self.class.as_deref().unwrap_or("base"),
            "base" | "road" | "factory" | "rally" | "race" | "rm" | "rm_base"
        ) {
            return Err("Choose base, road, factory, rally, race, rm or rm_base for ai.class.".into());
        }
        if self.tires_exact.is_some() && self.tires_max.is_some()
            || self.tires_max.as_deref().is_some_and(|s| s != "sports")
        {
            return Err("Use ai.tires_exact or the Studio sports-only filter tires_max: sports.".into());
        }
        let mut slots = BTreeSet::new();
        for pin in &self.pins {
            if !(1..=count).contains(&pin.slot) || !slots.insert(pin.slot) {
                return Err(format!("Each AI slot must be unique in 1–{count}.").into());
            }
        }
        Ok(())
    }

    fn score(&self, p: u32, w: u32) -> Option<f64> {
        Some(self.ps.as_ref().map_or(Some(0.), |r| r.score(p))? + self.kg.as_ref().map_or(Some(0.), |r| r.score(w))?)
    }

    fn legal(&self, kind: &str, rm: bool, has_body: bool) -> bool {
        match self.class.as_deref().unwrap_or("base") {
            "base" => !rm,
            "road" => kind == "road" && !rm,
            "factory" => kind == "factory" && !rm,
            "rally" => kind == "rally" && !rm,
            "race" => kind == "factory" || rm,
            "rm" => rm,
            "rm_base" => !rm && has_body,
            _ => false,
        }
    }

    fn candidates<'a>(
        &self,
        db: &'a measurements::Db,
        classes: &BTreeMap<String, u8>,
        extra: &'a super::worker::Extra,
    ) -> Result<Vec<Choice<'a>>> {
        let want = self.tires_exact.as_deref().map(grade).transpose()?;
        let mut pool = Vec::new();
        for (car, m) in &db.models {
            if !classes.contains_key(car) {
                continue;
            }
            let kind = m.class.as_str();
            if self.cars.as_ref().is_some_and(|v| !v.contains(car)) {
                continue;
            }
            let best = std::cell::Cell::new(f64::INFINITY);
            let pins = self
                .pins
                .iter()
                .filter(|p| &p.car == car && p.kit.is_some())
                .collect::<Vec<_>>();
            let mut push =
                |mut parts: Vec<String>, body: &'a str, kit: String, ps: u32, kg: u32, aero: [u32; 2], score: f64| {
                    if let Some(g) = want {
                        parts.retain(|p| tire(p).is_none());
                        if g != 0 {
                            parts.push(TIRES[g].to_owned());
                        }
                    }
                    let grade = parts.iter().find_map(|p| tire(p)).unwrap_or(0);
                    if !(1..=16).contains(&parts.len()) || self.tires_max.is_some() && grade != 1 {
                        return;
                    }
                    let tie = hex(format!("{}:{kit}", self.seed).as_bytes());
                    let conversion = if body == car { [0; 3] } else { m.conversion };
                    pool.push(Choice {
                        id: car,
                        body,
                        kit,
                        parts,
                        ps,
                        kg,
                        aero,
                        grade,
                        conversion,
                        score,
                        tie,
                    });
                    best.set(best.get().min(score));
                };
            // The fixed kits have separate tyre evidence. Never re-shoe a
            // Stage 2 row with an unmeasured compound.
            if want.is_none_or(|i| m.compounds.iter().any(|s| s == GRADES[i])) {
                for k in &m.fixed {
                    if !self.legal(kind, k.body.is_some(), m.body.is_some()) {
                        continue;
                    }
                    if let Some(score) = self.score(k.ps, k.kg) {
                        push(
                            k.parts.clone(),
                            k.body.as_deref().unwrap_or(car),
                            k.id.clone(),
                            k.ps,
                            k.kg,
                            k.aero,
                            score,
                        );
                    }
                }
            }
            if want.is_some_and(|i| i != 2) || self.tires_max.is_some() {
                continue;
            }
            // Compute the choice in measurement space first, then materialise
            // only winning candidates, score ties and specifically pinned kits.
            let mut ranked = Vec::new();
            for &[a, b, ps, kg, af, ar] in m.matrix.iter().chain(extra.get(car).into_iter().flatten()) {
                let (rm, mass) = &m.masses[a as usize];
                if !self.legal(kind, *rm != 0, m.body.is_some()) {
                    continue;
                }
                let Some(score) = self.score(ps, kg) else { continue };
                ranked.push((score, *rm, mass, &m.motors[b as usize], ps, kg, [af, ar]));
            }
            ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (score, rm, mass, motor, ps, kg, aero) in ranked {
                if pins.is_empty() && score > best.get() {
                    break;
                }
                let body = if rm == 0 {
                    car
                } else {
                    m.body.as_ref().ok_or("Missing measured RM body")?
                };
                let parts = format!("{mass} {motor} hard")
                    .split_whitespace()
                    .map(|k| db.serials[k].clone())
                    .collect::<Vec<_>>();
                let key = hex(&serde_json::to_vec(&(car, rm, &parts, body, "default"))?);
                let kit = format!("fit-{}", &key[..24]);
                if score <= best.get() || pins.iter().any(|p| p.kit.as_ref() == Some(&kit)) {
                    push(parts, body, kit, ps, kg, aero, score);
                }
            }
        }
        pool.sort_by(|a, b| a.score.total_cmp(&b.score).then_with(|| a.tie.cmp(&b.tie)));
        Ok(pool)
    }
}

/// Advice only. Enumerate the same scored pool as solve, across installed
/// games before the user has chosen the new title and allowlist mappings.
/// Neither local refinement IDs nor another model's kit are transferable.
pub struct Alternatives {
    pub ranked: Vec<Value>,
    pub kits: BTreeSet<(String, String)>,
    pub bases: BTreeSet<String>,
}
pub fn alternatives(root: &Path, mut ai: Ai, count: usize, installed: &BTreeMap<String, u8>) -> Result<Alternatives> {
    let db = measurements::db()?;
    ai.validate(count)?;
    ai.cars = None;
    let mut out = Alternatives {
        ranked: vec![],
        kits: BTreeSet::new(),
        bases: BTreeSet::new(),
    };
    for c in ai.candidates(db, installed, &super::worker::Extra::new())? {
        let pinned = ai
            .pins
            .iter()
            .any(|p| p.car == c.id && p.kit.as_deref() == Some(&c.kit));
        let first = out.bases.insert(c.id.into());
        if !pinned && (!first || out.ranked.len() >= 8) {
            continue;
        }
        if db.verify(root, c.id, None).is_err() || (c.body != c.id && db.verify(root, c.body, Some(c.id)).is_err()) {
            continue;
        }
        if pinned {
            out.kits.insert((c.id.into(), c.kit.clone()));
        }
        if first && out.ranked.len() < 8 {
            let kind = if c.body != c.id { "RM" } else { &db.models[c.id].class };
            out.ranked.push(
                json!({"id":c.id,"why":format!("Measured {} PS / {} kg · {} · {}",c.ps,c.kg,kind,GRADES[c.grade])}),
            );
        }
    }
    Ok(out)
}

pub struct Field {
    /// Editor-only names and kit handles. Never add these to playback JSON.
    pub picks: Vec<Value>,
    pub slots: Vec<Value>,
    pub details: String,
    pub records: String,
}

pub fn dependency(
    root: &Path,
    payload: &mut Value,
    db: &measurements::Db,
    id: &str,
    base: Option<&str>,
) -> Result<Vec<u8>> {
    let s = db.verify(root, id, base)?;
    payload["playback"]["indexes"][&id[..3]] = json!(s.index);
    payload["playback"]["cars"][id] = json!(s.hash);
    Ok(s.paints)
}

pub fn rm_base(root: &Path, payload: &mut Value, id: &str) -> Result<()> {
    let db = measurements::db()?;
    let body = db
        .models
        .get(id)
        .and_then(|m| m.body.as_deref())
        .ok_or_else(|| format!("{id} has no verified conversion."))?;
    dependency(root, payload, db, id, None)?;
    dependency(root, payload, db, body, Some(id))?;
    Ok(())
}

pub fn solve(root: &Path, payload: &mut Value, ai: &Ai, count: usize, track: &str, id: &str) -> Result<Field> {
    ai.validate(count)?;
    let db = measurements::db()?;
    let mut classes = BTreeMap::new();
    let installed = ["gt1", "gt2", "gt3", "gt4"]
        .into_iter()
        .filter(|g| root.join("content").join(g).join(g).join("index.ovi").is_file())
        .map(String::from)
        .collect::<Vec<_>>();
    let mut issues = Vec::new();
    for game in ai.games.as_ref().unwrap_or(&installed) {
        match content::classes(root, game) {
            Ok(c) => classes.extend(c),
            Err(e) if ai.games.is_none() => issues.push(e.to_string()),
            Err(e) => return Err(e),
        }
    }
    if let Some(body) = &ai.body {
        let ids = body.selected(root, db)?;
        classes.retain(|id, _| ids.contains(id))
    }
    for c in ai.cars.iter().flatten().chain(ai.pins.iter().map(|p| &p.car)) {
        if !classes.contains_key(c) || !db.models.contains_key(c) {
            return Err(format!("No installed Stage 2 model {c} in the selected games. Check Find IDs.").into());
        }
    }
    for c in ai.cars.iter().flatten() {
        let m = &db.models[c];
        if !ai.legal(&m.class, false, m.body.is_some()) && !(m.body.is_some() && ai.legal(&m.class, true, true)) {
            return Err(format!("The selected AI class excludes {c}.").into());
        }
        db.verify(root, c, None)?;
    }
    // Pinning a measured kit or changing a tie-break must not discard
    // that measurement. Neither changes the candidate physics or proposal.
    let mut request = serde_json::to_value(ai)?;
    request["pins"] = json!([]);
    request["seed"] = json!(0);
    let key = hex(&serde_json::to_vec(&(request, id, track, count))?);
    let extra = if ai.refine || super::worker::cached(&key) {
        if !ai.can_refine() {
            return Err("Refine uses Racing Hard only.".into());
        }
        super::worker::extra(root, db, track, &key, ai.refine, ai.proposals(db, &classes))?
    } else {
        super::worker::Extra::new()
    };
    let pool = ai.candidates(db, &classes, &extra)?;
    let mut used = BTreeMap::new();
    let mut ordered = vec![None; count];
    let mut verified = BTreeMap::new();
    let mut rejected = BTreeSet::new();
    for (i, pin) in ai.pins.iter().map(|p| (p.slot - 1, Some(p))).chain(
        (0..count)
            .filter(|i| !ai.pins.iter().any(|p| p.slot == i + 1))
            .map(|i| (i, None)),
    ) {
        loop {
            let c = pool
                .iter()
                .filter(|k| {
                    !rejected.contains(k.id)
                        && (ai.allow_duplicates || !used.contains_key(k.id))
                        && pin.is_none_or(|p| p.car == k.id && p.kit.as_ref().is_none_or(|id| *id == k.kit))
                })
                .min_by_key(|k| used.get(k.id).copied().unwrap_or(0));
            let Some(k) = c else {
                if let Some(p) = pin {
                    return Err(format!("Pinned rival {} ({}) violates class, tyre, duplicate or measurement constraints. Check its kit ID and limits.",p.slot,p.car).into());
                }
                return Err(format!(
                    "Only {} of {count} rivals fit. Widen the active range, change tyres or allow repeats. {}",
                    used.values().sum::<usize>(),
                    issues.first().map(String::as_str).unwrap_or("")
                )
                .into());
            };
            if !verified.contains_key(k.body) {
                let measured = (|| -> Result<_> {
                    let road = db.verify(root, k.id, None)?;
                    let alt = if k.id != k.body {
                        Some(db.verify(root, k.body, Some(k.id))?)
                    } else {
                        None
                    };
                    Ok((road, alt))
                })();
                let (road, alt) = match measured {
                    Err(e) if pin.is_some() || ai.cars.is_some() => return Err(e),
                    Err(e) => {
                        rejected.insert(k.id);
                        issues.push(e.to_string());
                        continue;
                    }
                    Ok(pair) => pair,
                };
                payload["playback"]["indexes"][&k.id[..3]] = json!(road.index);
                payload["playback"]["cars"][k.id] = json!(road.hash);
                let paints = if let Some(body) = alt {
                    payload["playback"]["cars"][k.body] = json!(body.hash);
                    body.paints
                } else {
                    road.paints
                };
                verified.insert(k.body, paints);
            }
            *used.entry(k.id).or_insert(0usize) += 1;
            ordered[i] = Some(k);
            break;
        }
    }
    let mut field = Field {
        picks: vec![],
        slots: vec![],
        records: String::new(),
        details: format!("{} distinct models • pinned and automatic slots", used.len()),
    };
    if !extra.is_empty() {
        field.details.push_str(&format!(
            " • {} local measurements",
            extra.values().map(Vec::len).sum::<usize>()
        ));
    }
    for (i, k) in ordered.into_iter().flatten().enumerate() {
        let paints = &verified[k.body];
        let codes = if paints.is_empty() {
            "-".into()
        } else {
            paints.iter().map(|x| format!("{x:02x}")).collect::<String>()
        };
        let [selector, front, rear] = k.conversion;
        let [af, ar] = k.aero;
        let tyre = GRADES[k.grade];
        field.picks.push(
            json!({"car":k.id,"body":k.body,"kit":k.kit,"ps":k.ps,"kg":k.kg,"tyre":tyre,
            "pinned":ai.pins.iter().any(|p|p.slot==i+1)}),
        );
        field.slots.push(json!({"car":k.id,"body":k.body,"ps":k.ps,"kg":k.kg,"aero":k.aero,"conversion":{"selector":selector,"front":front,"rear":rear},"paints":paints,"tyres":tyre,"parts":k.parts}));
        field.records.push_str(&format!(
            "\nslot\t{}\t{}\t{}\t{}\t{af}\t{ar}\t{selector}\t{front}\t{rear}\t{codes}\t{tyre}\t{}",
            k.id,
            k.body,
            k.ps,
            k.kg,
            k.parts.join("\t")
        ));
        let body = if k.id == k.body {
            String::new()
        } else {
            format!(" → {} (RM)", k.body)
        };
        let paint = if paints.is_empty() {
            "default paint".to_owned()
        } else {
            format!("{} paints", paints.len())
        };
        let pin = if ai.pins.iter().any(|p| p.slot == i + 1) {
            "  pinned"
        } else {
            ""
        };
        field.details.push_str(&format!(
            "\n{:02}  {}{body}   {} PS / {} kg   {tyre}   •   {paint}{pin}\n      {}",
            i + 1,
            k.id,
            k.ps,
            k.kg,
            k.kit
        ));
    }
    if !issues.is_empty() {
        field.details.push_str(&format!(
            "\nSkipped {} incompatible sources. {}",
            issues.len(),
            issues[0]
        ))
    }
    Ok(field)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_targets() {
        let band = json!({"min":200,"target":255,"max":300});
        let mut ai: Ai = serde_json::from_value(json!({"ps":band})).unwrap();
        ai.validate(15).unwrap();
        assert_eq!(ai.score(255, 4000), Some(0.));
        assert_eq!(ai.score(255, 501), Some(0.));
        ai.kg = Some(Range {
            min: 800,
            target: 950,
            max: 1050,
        });
        assert_eq!(ai.score(255, 501), None);
        ai.ps = None;
        assert_eq!(ai.score(999, 950), Some(0.));
        ai.kg = None;
        assert!(ai.validate(15).is_err());
    }
    #[test]
    fn ambiguous_pins_or_untrusted_parts_are_refused() {
        let pin = json!({"slot":1,"car":"gt2-a222n"});
        let ai: Ai = serde_json::from_value(json!({"ps":{"min":1,"target":200,"max":300},"pins":[pin,pin]})).unwrap();
        assert!(ai.validate(5).is_err());
        assert!(serde_json::from_value::<Pin>(json!({"slot":2,"car":"x","parts":["raw"]})).is_err());
        assert!(serde_json::from_value::<Ai>(json!({"refine":true})).is_err());
    }
}
