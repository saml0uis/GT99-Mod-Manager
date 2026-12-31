//! Explicit, bounded local Refine Grid. Same data-only job/result contract as
//! GT99LAB studio/evaluator.py. No worker image, save or content is shipped.
use super::*;
use measurements::{Db, Model};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
const IMAGE: &str = "7556364744e774800a85463e80454d3d17b9dd0c374a7b703816928acd60f3bd";
type Plans = BTreeMap<String, Vec<(usize, usize)>>;
pub type Extra = BTreeMap<String, Vec<[u32; 6]>>;

fn packed(out: &mut Vec<u8>, s: &str) -> Result<()> {
    if !(1..=100).contains(&s.len()) || !s.bytes().all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_')) {
        return Err("Invalid job identifier".into());
    }
    out.push(s.len() as u8);
    out.extend(s.as_bytes());
    Ok(())
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

fn image(stock: &[u8], db: &Db, plans: &Plans) -> Result<Vec<u8>> {
    if hex(stock) != STOCK || !(1..=15).contains(&plans.len()) {
        return Err("Unverified original or job size".into());
    }
    let mut data = stock.to_vec();
    data.resize(57_275_392, 0);
    let writes: Vec<(usize, String)> = serde_json::from_str(include_str!(env!("GT99_WORKER_PROFILE", "Use Release.ps1 to derive the guarded worker profile from stock 0.9.3")))?;
    for (off, s) in writes {
        for i in (0..s.len()).step_by(2) {
            *data.get_mut(off + i / 2).ok_or("Invalid worker offset")? = u8::from_str_radix(&s[i..i + 2], 16)?;
        }
    }
    if hex(&data) != IMAGE {
        return Err("Evaluator image verification failed".into());
    }
    let mut work = Vec::new();
    let mut router = vec![0; 4 + 4 * plans.len()];
    router[0] = plans.len() as u8;
    for (i, (id, items)) in plans.iter().enumerate() {
        if !(1..=3).contains(&items.len()) || !(9..=12).contains(&id.len()) {
            return Err("Invalid evaluator model".into());
        }
        let offset = (router.len() as u32).to_le_bytes();
        router[4 * i + 4..4 * i + 8].copy_from_slice(&offset);
        packed(&mut router, id)?;
        router.extend([0, 1]);
        packed(&mut router, &db.serials["hard"])?;
        let model = &db.models[id];
        let [sel, front, rear] = model.conversion;
        let mut group = vec![id.len() as u8, u8::from(i + 1 == plans.len()), items.len() as u8, 0];
        group.extend(id.as_bytes());
        group.resize(16 + 132, 0);
        group[44..46].copy_from_slice(&sel.to_le_bytes());
        group[98] = front.try_into()?;
        group[99] = rear.try_into()?;
        for &(a, b) in items {
            let (rm, mass) = &model.masses[a];
            let mut parts = mass
                .split_whitespace()
                .chain(model.motors[b].split_whitespace())
                .chain(["hard"]);
            let n = parts.clone().count();
            if n > 16 {
                return Err("Too many fitted components.".into());
            }
            group.extend([*rm, n as u8]);
            for p in &mut parts {
                packed(&mut group, &db.serials[p])?;
            }
        }
        work.extend(((group.len() + 4) as u32).to_le_bytes());
        work.extend(group);
    }
    work.extend([0; 4]);
    // The two reserved data locations are fixed by IMAGE.
    const OFFSET: usize = 57_076_281;
    let marker = b"GT99-WORK-V1";
    let start = data
        .windows(marker.len())
        .position(|s| s == marker)
        .ok_or("Missing job area")?;
    if work.len() > 65536
        || router.len() >= 3524
        || u32_at(&data, OFFSET) != 880
        || u32_at(&data, OFFSET + 4) != 3524
        || !data[start + marker.len()..start + 65536].iter().all(|v| *v == 0)
    {
        return Err("Invalid evaluator layout".into());
    }
    data[start..start + work.len()].copy_from_slice(&work);
    data[OFFSET..OFFSET + router.len()].copy_from_slice(&router);
    Ok(data)
}

fn decode(buf: &[u8], id: &str, m: &Model, n: usize, count: usize, (a, b): (usize, usize)) -> Result<[u32; 6]> {
    if buf.len() < 1160 || u32_at(buf, 0) != n as u32 || buf[4] != id.len() as u8 || buf[6] != count as u8 {
        return Err("Incomplete evaluator response".into());
    }
    let rec = &buf[428..1160];
    let ps = u32_at(buf, 416);
    let kg = u32_at(buf, 420);
    let af = u32_at(rec, 356);
    let ar = u32_at(rec, 360);
    let classic = id.starts_with("gt2-");
    let rm = m.masses[a].0 as u32;
    let [sel, f, r] = m.conversion;
    if buf[184] != u8::from(!classic)
        || !(1..2200).contains(&ps)
        || !(1..4500).contains(&kg)
        || kg != u32_at(rec, 388)
        || rec[210] != rec[294]
        || u32::from(rec[210]) != m.grip
        || (!classic && buf[62..66] != [2, 0, 2, 0])
        || (classic && u32_at(rec, 0).checked_add(4 * rm) != Some(u32_at(rec, 12)))
        || (rm != 0 && (buf[68..70] != sel.to_le_bytes() || af != f as u32 || ar != r as u32))
    {
        return Err(format!("Native power, weight, tyre or body check failed for {id}.").into());
    }
    Ok([a as u32, b as u32, ps, kg, af, ar])
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn evaluate(root: &Path, db: &Db, plans: &Plans, track: &str, titles: &BTreeSet<&str>) -> Result<Extra> {
    let path = env::temp_dir().join(format!(
        "GT99-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    guard(&path)?;
    fs::create_dir(&path)?;
    let tmp = Temp(path);
    let d = &tmp.0;
    for folder in ["saves", "content"] {
        fs::create_dir(d.join(folder))?;
    }
    let original = super::rims::original(root)?;
    let raw = read(&original, 70_000_000)?;
    let data = image(&raw, db, plans)?;
    let exe = d.join("career.exe");
    fs::write(&exe, &data)?;
    let mut league = raw[47_251_168..47_251_168 + 48_474].to_vec();
    league.extend(format!("\nevent\tcustom-midnight\tMidnight\topen\tMidnight Series\npart-tier\t0\ngrid\t6\nlevel\tb\napart\npace\t113\t124\nrace\t1\t{track}\npays\t25000\t10000\t5000\t2500\t1500\t1000\n").as_bytes());
    fs::write(d.join("league-events.tsv"), league)?;
    fs::write(d.join("menu.json"), serde_json::to_vec(&content::layout(root)?)?)?;
    fs::write(
        d.join("game.cfg"),
        "physics = master\nleague-physics = own\nunits = km/h\ndifficulty = hard\ndebug-grid = standard\nmixed-fields = on\n",
    )?;
    fs::write(
        d.join("script.txt"),
        format!(
            "wait 0.5\nkey enter\nwait 0.7\n{}key enter\nwait 0.65\nkey enter\nwait 1.1\nkey enter\nwait 1.1\nwait 12\n",
            "key down\n".repeat(6)
        ),
    )?;
    let starter = content::classes(root, "gt2")?
        .into_keys()
        .find(|s| db.models.contains_key(s) && db.verify(root, s, None).is_ok())
        .ok_or("No verified GT2 starter.")?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(d)
        .arg("--content")
        .arg(d.join("content"))
        .arg("--game")
        .arg(root.join("content/game"))
        .arg("--layout")
        .arg(d.join("menu.json"))
        .arg("--saves")
        .arg(d.join("saves"))
        .arg("--test-garage")
        .arg(starter);
    for game in ["gt2", "gt1", "gt3", "gt4"] {
        if titles.contains(game) {
            cmd.arg("--ovol-root").arg(root.join("content").join(game));
        }
    }
    let size = [5, 7, 9, 11, 15]
        .into_iter()
        .find(|&v| v >= plans.len())
        .ok_or("Oversized job")?;
    let order =
        "000".repeat(size - plans.len()) + &(0..plans.len()).rev().map(|i| format!("{i:03}")).collect::<String>();
    for k in env::vars_os()
        .map(|p| p.0)
        .filter(|k| k.to_string_lossy().to_lowercase().starts_with("gtl-event-custom-"))
    {
        cmd.env_remove(k);
    }
    let output = d.join("native.log");
    let log = fs::File::create_new(&output)?;
    cmd.env("GT99_PAGES", format!("{:<64}", "gtl-event-custom-midnight"))
        .env("gtl-event-custom-midnight", order)
        .arg("--headless")
        .arg(d)
        .arg("--script")
        .arg(d.join("script.txt"))
        .args(["--size", "320x180", "--no-record"])
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08004000);
    }
    verify(&exe, &hex(&data))?;
    drop(data);
    drop(raw);
    let start = Instant::now();
    let mut child = cmd.spawn()?;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > Duration::from_secs(100) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Native check timed out. No result saved.".into());
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    drop(cmd);
    let bytes = read(&output, 32 << 20)?;
    if !status.success() {
        let err = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(750)..]);
        return Err(format!("Native check stopped ({status}) {err}").into());
    }
    let mut responses = bytes
        .windows(8)
        .enumerate()
        .filter(|(_, v)| *v == b"99TRAGT1")
        .map(|(i, _)| &bytes[i + 8..]);
    let mut result = Extra::new();
    for (id, pairs) in plans {
        let mut rows = Vec::new();
        for (i, p) in pairs.iter().enumerate() {
            rows.push(decode(
                responses
                    .next()
                    .ok_or_else(|| format!("Incomplete GT99 check ({status}). No results saved."))?,
                id,
                &db.models[id],
                i,
                pairs.len(),
                *p,
            )?);
        }
        result.insert(id.clone(), rows);
    }
    if !status.success() || responses.next().is_some() {
        return Err("Unexpected native check result. Nothing saved.".into());
    }
    Ok(result)
}

// Cache by version, reviewed source, proposal and installed indices. A cache
// can never supply a serial, selector, command, track or file name.
pub fn cached(source: &str) -> bool {
    env::var_os("LOCALAPPDATA").is_some_and(|p| {
        PathBuf::from(p)
            .join("GT99ModManager/measurements")
            .join(source)
            .is_dir()
    })
}
pub fn extra(
    root: &Path,
    db: &Db,
    track: &str,
    source: &str,
    run: bool,
    proposals: Vec<(String, Vec<(usize, usize)>)>,
) -> Result<Extra> {
    let mut plans = Plans::new();
    let mut titles = BTreeSet::from(["gt2", &track[..3]]);
    for (id, pairs) in proposals {
        if plans.len() == 15 {
            break;
        }
        let m = &db.models[&id];
        if db.verify(root, &id, None).is_err() {
            continue;
        }
        if pairs.iter().any(|&(a, _)| m.masses[a].0 != 0)
            && m.body
                .as_deref()
                .is_none_or(|body| db.verify(root, body, Some(&id)).is_err())
        {
            continue;
        }
        titles.insert(&db.models.get_key_value(&id).unwrap().0[..3]);
        plans.insert(id, pairs);
    }
    if plans.is_empty() {
        if run {
            return Err("No further combinations improve this target. The measured field is unchanged.".into());
        }
        return Ok(Extra::new());
    }
    let indexes = titles
        .iter()
        .map(|s| content::index(root, s))
        .collect::<Result<Vec<_>>>()?;
    let key = hex(&serde_json::to_vec(&("grid-1", IMAGE, track, source, indexes, &plans))?);
    let folder = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing local settings directory")?)
        .join("GT99ModManager/measurements")
        .join(source);
    let file = folder.join(format!("{key}.json"));
    guard(&file)?;
    if !file.try_exists()? {
        if !run {
            return Ok(Extra::new());
        }
        let rows = evaluate(root, db, &plans, track, &titles)?;
        let body = serde_json::to_vec(&(&key, &rows))?;
        fs::create_dir_all(&folder)?;
        put(&file, &serde_json::to_vec(&(hex(&body), rows))?)?;
    }
    let (checksum, rows): (String, Extra) = serde_json::from_slice(&read(&file, 32 << 10)?)?;
    if checksum != hex(&serde_json::to_vec(&(&key, &rows))?) || plans.len() != rows.len() {
        return Err("Damaged measurement cache. Clear the local measurements folder.".into());
    }
    for (id, pairs) in plans {
        let data = rows.get(&id).ok_or("Unknown measurement")?;
        let m = &db.models[&id];
        if pairs.len() != data.len() {
            return Err("Incomplete measurement".into());
        }
        for ((a, b), &[x, y, p, w, f, r]) in pairs.into_iter().zip(data) {
            if x as usize != a
                || y as usize != b
                || !(1..2200).contains(&p)
                || !(1..4500).contains(&w)
                || f > 255
                || r > 255
                || (m.masses[a].0 != 0 && [f, r] != [m.conversion[1] as u32, m.conversion[2] as u32])
            {
                return Err("Invalid local measurement".into());
            }
        }
    }
    Ok(rows)
}
