//! An event's checks: the merged event document ([`crate::layers`]) made into its [`EventPlan`]. Each error
//! names the file, line and column of the layer that writes the bad value.

use ovol::models::records::event::{Event, EventKind, Param, Rewards};
use ovol::models::records::league::{
    APART, Complete, EVENT_PREFIX, EventPlan, EventWords, Format, LEVEL, Leave, Need, PACE, PART_TIER, RivalsNot,
    Round, RoundCourse, SeriesRules,
};
use ovol::models::records::value::Value;

use super::schema::{CompleteYaml, EntryYaml, EventFile, FormatYaml, LeaveYaml, NeedYaml, PartLimit, RaceYaml, Range};
use super::{
    ASPIRATIONS, CAR_KINDS, DRIVETRAINS, GRIDS, ID_LENGTH, LEVELS, MOST_LAPS, MOST_MINUTES, NOT_STOCK, PART_KINDS,
    PRIZE_WHEN, TAGS_FILE, TIRES, TIRES_MAX, TUNINGS, is_content, is_word, version,
};
use crate::insert::{Errors, is_id};
use crate::layers::Merged;
use crate::yaml::Spanned;

/// An event, read and checked, before the leagues give it its order.
pub(super) struct Planned {
    /// The event's own file as the errors name it.
    pub(super) file: String,
    /// Where `id` is written, as `file:line:column`.
    pub(super) id_at: String,
    pub(super) plan: EventPlan,
}

pub(super) fn param(name: &str, value: Value) -> Param {
    Param { name: name.into(), value }
}

pub(super) fn texts(of: &[String]) -> Value {
    Value::List(of.iter().map(|t| Value::Text(t.clone())).collect())
}

/// Rules with the line and column the merged document writes them at.
type RulesAt = Vec<(u64, u64, Param)>;

/// A rule whose value is one of `of`.
fn one_of(e: &mut Errors<'_>, rules: &mut RulesAt, name: &str, v: Option<&Spanned<String>>, of: &[&str]) {
    let Some(v) = v else { return };
    if !of.contains(&v.value.as_str()) {
        e.at(v, format!("{name} `{}`: not one of {}", v.value, of.join(", ")));
    }
    rules.push((v.referenced.line(), v.referenced.column(), param(name, Value::Text(v.value.clone()))));
}

/// A rule whose value is a list, each item taken by `fits`.
fn list(
    e: &mut Errors<'_>,
    rules: &mut RulesAt,
    name: &str,
    v: Option<&Spanned<Vec<String>>>,
    what: &str,
    fits: &dyn Fn(&str) -> bool,
) {
    let Some(v) = v else { return };
    if v.value.is_empty() {
        e.at(v, format!("{name}: empty (leave the rule out)"));
    }
    for x in v.value.iter().filter(|x| !fits(x)) {
        e.at(v, format!("{name} `{x}`: not {what}"));
    }
    rules.push((v.referenced.line(), v.referenced.column(), param(name, texts(&v.value))));
}

/// The two rules of a figure with a least and a greatest value (`names`: the rule for `min`, then for `max`).
fn range(e: &mut Errors<'_>, rules: &mut RulesAt, field: &str, v: Option<&Spanned<Range>>, names: [&str; 2]) {
    let Some(v) = v else { return };
    let (line, column) = (v.referenced.line(), v.referenced.column());
    match (v.value.min, v.value.max) {
        (None, None) => e.at(v, format!("{field}: neither min nor max (leave the rule out)")),
        (Some(a), Some(b)) if a > b => e.at(v, format!("{field}: min {a} is above max {b}")),
        _ => {}
    }
    for (name, n) in names.into_iter().zip([v.value.min, v.value.max]) {
        if let Some(n) = n {
            rules.push((line, column, param(name, Value::Int(n.into()))));
        }
    }
}

/// The rules of an `entry` or `stock` block, as the career names them, in the order the merged document writes
/// them: an earlier layer's rules first, then the later layer's own.
fn rules(e: &mut Errors<'_>, y: &EntryYaml, tags: &EventWords) -> Vec<Param> {
    let mut r: RulesAt = Vec::new();
    range(e, &mut r, "power_hp", y.power_hp.as_ref(), ["power_min", "power_max"]);
    range(e, &mut r, "torque_nm", y.torque_nm.as_ref(), ["torque_min_nm", "torque_max_nm"]);
    range(e, &mut r, "weight_kg", y.weight_kg.as_ref(), ["weight_min_kg", "weight_max_kg"]);
    range(e, &mut r, "hp_per_tonne", y.hp_per_tonne.as_ref(), ["hp_per_tonne_min", "hp_per_tonne_max"]);
    range(e, &mut r, "displacement_cc", y.displacement_cc.as_ref(), ["displacement_min_cc", "displacement_max_cc"]);
    range(e, &mut r, "length_mm", y.length_mm.as_ref(), ["length_min_mm", "length_max_mm"]);
    range(e, &mut r, "year", y.year.as_ref(), ["year_min", "year_max"]);
    one_of(e, &mut r, "drivetrain", y.drivetrain.as_ref(), &DRIVETRAINS);
    one_of(e, &mut r, "aspiration", y.aspiration.as_ref(), &ASPIRATIONS);
    one_of(e, &mut r, "car_kind", y.car_kind.as_ref(), &CAR_KINDS);
    one_of(e, &mut r, "tires", y.tires.as_ref(), &TIRES);
    one_of(e, &mut r, "tires_max", y.tires_max.as_ref(), &TIRES_MAX);
    one_of(e, &mut r, "tuning", y.tuning.as_ref(), &TUNINGS);
    let country = |c: &str| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase());
    list(e, &mut r, "countries", y.countries.as_ref(), "a country (ISO 3166, two capitals)", &country);
    list(e, &mut r, "makers", y.makers.as_ref(), "a maker id", &|m| is_id(m, false));
    let worded = |t: &str| tags.tag_words(&[t]).is_some();
    list(e, &mut r, "tags", y.tags.as_ref(), &format!("a tag with words in {TAGS_FILE}"), &worded);
    list(e, &mut r, "not_tags", y.not_tags.as_ref(), "a tag", &is_word);
    list(e, &mut r, "cars", y.cars.as_ref(), "a car's content ID", &is_content);
    if let Some(p) = &y.parts {
        let mut limits = Vec::new();
        for (kind, limit) in &p.value.0 {
            if !PART_KINDS.contains(&kind.as_str()) {
                e.at(limit, format!("parts `{kind}`: not a part kind"));
            }
            match limit.value {
                PartLimit::Any => {}
                PartLimit::None => limits.push(Value::Text(format!("{kind}=0"))),
                PartLimit::Stage(n) => limits.push(Value::Text(format!("{kind}={n}"))),
            }
        }
        if !limits.is_empty() {
            r.push((p.referenced.line(), p.referenced.column(), param("parts", Value::List(limits))));
        }
    }
    r.sort_by_key(|x| (x.0, x.1));
    r.into_iter().map(|x| x.2).collect()
}

/// One race of an event.
fn round(e: &mut Errors<'_>, y: &RaceYaml, endurance: bool) -> Round {
    let mut r = Round::default();
    match (&y.laps, &y.minutes) {
        (Some(l), None) => {
            if !(1..=MOST_LAPS).contains(&l.value) {
                e.at(l, format!("laps {}: 1 to {MOST_LAPS}", l.value));
            }
            r.laps = l.value;
        }
        (None, Some(m)) => {
            if !(1..=MOST_MINUTES).contains(&m.value) {
                e.at(m, format!("minutes {}: 1 to {MOST_MINUTES}", m.value));
            }
            if !endurance {
                e.at(m, "minutes: only an endurance event has a race by the clock");
            }
            r.minutes = u16::try_from(m.value).ok();
        }
        _ => e.at(&y.courses, "a race has laps or minutes, one of them"),
    }
    if y.courses.value.is_empty() {
        e.at(&y.courses, "courses: empty");
    }
    for (k, c) in y.courses.value.iter().enumerate() {
        if !is_content(&c.value) {
            e.at(c, format!("course `{}`: not a course's content ID", c.value));
        }
        if y.courses.value[..k].iter().any(|o| o.value == c.value) {
            e.at(c, format!("course {} twice", c.value));
        }
        let own = y.stand_in_laps.0.iter().find(|(id, _)| *id == c.value).map(|(_, n)| n.value);
        r.courses.push(RoundCourse { id: c.value.clone(), laps: own });
    }
    for (id, n) in &y.stand_in_laps.0 {
        if !y.courses.value.iter().any(|c| c.value == *id) {
            e.at(n, format!("stand_in_laps {id}: not one of the race's courses"));
        }
        if y.minutes.is_some() {
            e.at(n, format!("stand_in_laps {id}: the race is by the clock"));
        }
        if !(1..=MOST_LAPS).contains(&n.value) {
            e.at(n, format!("stand_in_laps {id} {}: 1 to {MOST_LAPS}", n.value));
        }
    }
    r
}

/// Where an event's file is: the file as the errors name it, its name after the number and without `.yaml`, and
/// the league and the page of its folders.
pub(super) struct Placing<'a> {
    pub(super) file: &'a str,
    pub(super) stem: &'a str,
    pub(super) league: &'a str,
    pub(super) page: &'a str,
}

/// The plan of one event, with `order` 0: `merged` is its file over its page's and its league's values, `words`
/// the shared ones.
pub(super) fn plan(merged: &Merged, placing: &Placing<'_>, words: &EventWords) -> Result<Planned, String> {
    plan_grid(merged, placing, words, *GRIDS.end())
}

/// The retail adapter has a separate grid capability. The game's own authoring limit stays unchanged.
pub(super) fn plan_grid(merged: &Merged, placing: &Placing<'_>, words: &EventWords, max: u32) -> Result<Planned, String> {
    let f: EventFile = merged.read()?;
    let f = &f;
    let name = placing.file;
    let mut e = Errors { file: name, layers: Some(merged), all: Vec::new() };
    version(&mut e, &f.version);
    let id = &f.id.value;
    let own = id.strip_prefix(EVENT_PREFIX).is_some_and(|rest| !rest.is_empty() && is_id(rest, false));
    if !own || id.len() > ID_LENGTH {
        let chars = "lowercase letters, digits, `-`";
        e.at(&f.id, format!("id `{id}`: not {EVENT_PREFIX}<name> ({chars}; at most {ID_LENGTH} characters)"));
    } else if id.strip_prefix(EVENT_PREFIX) != Some(placing.stem) {
        e.at(&f.id, format!("id {id}: the file is named {} after its number", placing.stem));
    }
    if f.name.value.trim().is_empty() || f.name.value.trim() != f.name.value {
        e.at(&f.name, "name: empty, or with spaces around it");
    }
    let format = match f.format.as_ref().map(|x| x.value) {
        None | Some(FormatYaml::Single) => Format::Single,
        Some(FormatYaml::Series) => Format::Series,
        Some(FormatYaml::Endurance) => Format::Endurance,
    };
    let endurance = format == Format::Endurance;
    let entry = rules(&mut e, &f.entry, words);
    let mut stock = Vec::new();
    if let Some(s) = &f.stock {
        stock = rules(&mut e, &s.value, words);
        for p in stock.iter().filter(|p| NOT_STOCK.contains(&p.name.as_str())) {
            e.at(s, format!("stock {}: the car as bought has no parts (the rule belongs in entry)", p.name));
        }
        if stock.is_empty() {
            e.at(s, "stock: empty (leave it out)");
        }
    }
    let mut params = Vec::new();
    params.extend(f.part_tier.map(|n| param(PART_TIER, Value::Int(n.into()))));
    let o = f.opponents.as_ref();
    if let Some(l) = o.and_then(|o| o.level.as_ref()) {
        if !LEVELS.contains(&l.value.as_str()) {
            e.at(l, format!("level `{}`: not one of {}", l.value, LEVELS.join(", ")));
        }
        params.push(param(LEVEL, Value::Text(l.value.clone())));
    }
    if o.and_then(|o| o.apart).unwrap_or(true) {
        params.push(param(APART, Value::Int(1)));
    }
    if let Some(p) = o.and_then(|o| o.pace_s.as_ref()) {
        let [a, b] = p.value;
        if !(1.0..1000.0).contains(&a) || !(1.0..1000.0).contains(&b) {
            e.at(p, "pace_s: seconds from 1 to under 1000");
        } else if a >= b {
            e.at(p, "pace_s: the fastest lap first");
        }
        for (name, s) in PACE.into_iter().zip([a, b]) {
            params.push(param(name, Value::Int((s * 1000.0).round() as i64)));
        }
    }
    let mut grid = 6;
    if let Some(g) = o.and_then(|o| o.grid.as_ref()) {
        if !(*GRIDS.start()..=max).contains(&g.value) {
            e.at(g, format!("grid {}: {} to {}", g.value, GRIDS.start(), max));
        }
        grid = g.value;
    }
    let rounds: Vec<Round> = f.races.value.iter().map(|r| round(&mut e, r, endurance)).collect();
    match (format, rounds.len()) {
        (_, 0) => e.at(&f.races, "races: an event has a race"),
        (Format::Endurance, 2..) => e.at(&f.races, "races: an endurance event is one race"),
        (Format::Series, 1) => e.at(&f.races, "races: a series has two races or more (one race: format single)"),
        _ => {}
    }
    if f.pays.value.is_empty() {
        e.at(&f.pays, "pays: the credits by place, 1st first");
    }
    if let Some(b) = f.title_bonus.as_ref().filter(|_| format != Format::Series) {
        e.at(b, "title_bonus: only a series has a title");
    }
    if let Some(p) = f.points.as_ref() {
        if format != Format::Series {
            e.at(p, "points: only a series has points");
        }
        if p.value.is_empty() || p.value.windows(2).any(|w| w[0] < w[1]) {
            e.at(p, "points: by place, 1st first, never rising");
        }
    }
    if let Some(s) = f.series.as_ref().filter(|_| format != Format::Series) {
        e.at(s, "series: only for format series");
    }
    if let Some(c) = f.complete.as_ref().filter(|_| format != Format::Single) {
        e.at(c, "complete: only for format single");
    }
    let mut prizes = Vec::new();
    let mut prize_when = None;
    if let Some(p) = &f.prize {
        if p.cars.value.is_empty() {
            e.at(&p.cars, "prize cars: empty (leave the prize out)");
        }
        for c in &p.cars.value {
            if !is_content(&c.value) {
                e.at(c, format!("prize car `{}`: not a car's content ID", c.value));
            }
            prizes.push(c.value.clone());
        }
        if let Some(w) = &p.when {
            if !PRIZE_WHEN.contains(&w.value.as_str()) {
                e.at(w, format!("prize when `{}`: not one of {}", w.value, PRIZE_WHEN.join(", ")));
            } else if w.value == "series_win" && format != Format::Series {
                e.at(w, "prize when series_win: the event is no series");
            }
            prize_when = Some(w.value.clone());
        }
    }
    let mut needs = Vec::new();
    for n in &f.needs {
        let need = match n.value {
            NeedYaml::Prize => Need::Prize,
            NeedYaml::Wet => Need::Wet,
        };
        if need == Need::Prize && prizes.is_empty() {
            e.at(n, "needs prize: the event has no prize cars");
        }
        if needs.contains(&need) {
            e.at(n, "needs: named twice");
        }
        needs.push(need);
    }
    let rivals_not = f.rivals_not.as_ref().map(|r| {
        if !is_word(&r.tag.value) {
            e.at(&r.tag, format!("rivals_not tag `{}`: not a tag", r.tag.value));
        }
        if r.courses.value.is_empty() {
            e.at(&r.courses, "rivals_not courses: empty");
        }
        for c in r.courses.value.iter().filter(|c| !is_content(&c.value)) {
            e.at(c, format!("rivals_not course `{}`: not a course's content ID", c.value));
        }
        RivalsNot { tag: r.tag.value.clone(), courses: r.courses.value.iter().map(|c| c.value.clone()).collect() }
    });
    let complete = match f.complete.as_ref().map(|c| c.value) {
        None | Some(CompleteYaml::AllWon) => Complete::AllWon,
        Some(CompleteYaml::AllFinished) => Complete::AllFinished,
        Some(CompleteYaml::AnyWon) => Complete::AnyWon,
    };
    let mut series = SeriesRules::default();
    if let Some(s) = f.series.as_ref().map(|s| &s.value) {
        series.same_car = s.same_car.unwrap_or(series.same_car);
        series.tuning_between = s.tuning_between.unwrap_or(series.tuning_between);
        series.leave = match s.leave {
            None | Some(LeaveYaml::Resume) => Leave::Resume,
            Some(LeaveYaml::Forfeit) => Leave::Forfeit,
        };
    }
    e.done()?;
    let rewards = Rewards {
        credits_by_place: f.pays.value.clone(),
        points_by_place: f.points.as_ref().map(|p| p.value.clone()).unwrap_or_default(),
        bonus: f.title_bonus.as_ref().map(|b| b.value),
        ..Rewards::default()
    };
    let event = Event {
        id: id.clone(),
        names: vec![("en-US".into(), f.name.value.clone())],
        kind: if endurance { EventKind::Endurance } else { EventKind::Race },
        group: Some(placing.page.to_string()),
        order: 0,
        races: Vec::new(),
        license: None,
        requires: Vec::new(),
        rules: entry,
        rewards,
        params,
        rows: Vec::new(),
    };
    let league = placing.league.to_string();
    let (who, what) = (rivals_not, format);
    let plan = EventPlan {
        event,
        league,
        format: what,
        rounds,
        grid,
        prizes,
        prize_when,
        needs,
        rivals_not: who,
        stock,
        complete,
        series,
    };
    let id_at = merged.place(f.id.referenced.line(), f.id.referenced.column()).0;
    Ok(Planned { file: name.to_string(), id_at, plan })
}
