//! Optional, manager-reviewed 0.9.3 rim shop. Installation always starts with
//! the verified original or Events 1.1. The game never loads code from MODS.
use super::*;
use serde_json::{Value, json};
// The external distribution is accepted as a single reviewed unit.
// No descriptor can choose an executable, path or DLL.
pub const LIMIT: u64 = 12 << 20;
const APPROVED: &str = include_str!("approved.txt");
pub fn approved() -> &'static str {
    APPROVED.lines().next().unwrap()
}
fn profile() -> &'static str {
    APPROVED.lines().nth(1).unwrap()
}
// Standalone preview 6 receipts predate the RC archive. Keep only their
// exact profile and renderer as inputs to the existing upgrade verifier.
const STANDALONE: &str = "6d87e5b18fd5cf6400097492e023e14328239505b003df5417299eb14e43d33a";
const STANDALONE_DLL: &str = "a76cbd6a47e899e0d9d7aacc4b2b0d65edc0925704ee0fb34c95ecf2640dc60c";
const SIX: &str = "427dd226daa995f48dca67f592d0d8879d6bd52a61fc7e0829a9f5dc62a26b42";
const SIX_DLL: &str = "54d79b3850b16b52d599ba282fb6b68ce6c47d40f550100cf6dd2c4f2ddc2611";
// private.3 used the same hooks, shader, shop schema and compressed designs.
// Only its runtime DLL changed. info() still reconstructs the *whole* image.
const PREVIOUS: &str = "8cc434c2a9b2a1491e289b75d6c81586773f15a7f91842439d62fbd4fcce7f00";
const PREVIOUS_DLL: &str = "792f7ac831ae00c120e611010b9806a64f94d7369c2c1fa58edca4160c5126a0";
// private.4 and 0.3 manager preview 1 have the current image layout,
// but require a renderer refresh even with unchanged catalogue inputs.
const FOUR: &str = "44a77b67b12bfad7f66af3bf8baa72fb5e98dd109fc88287bff4c72f557d3b00";
const FOUR_DLL: &str = "06ee401d9c040342aa46555ff581d4d8c1978d23719e0c8fedc8eb8ddef36781";
// Manager preview 2 shipped with the generation-specific tyre profile.
const FIVE: &str = "19a03384fd6b03d30bf733fc2459afc65fe5facbc8de0ccf4970e7ec9cb0222f";
const FIVE_DLL: &str = "08e1fc8d01f918679ca6bd588281df96fb7df753b6788f7cab9d80369707a7f4";
const SIZE: usize = 57_074_688;
const POSITION: usize = 0x37e3000;

fn n(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
fn set(b: &mut [u8], i: usize, v: usize) {
    b[i..i + 4].copy_from_slice(&u32::try_from(v).unwrap().to_le_bytes())
}
fn path(root: &Path) -> PathBuf {
    root.join("GT99Manager/packages")
        .join(format!("{}.gtmod", approved()))
}
// When a verified installation outlives its archive, reconstruct from the
// *installed* profile only. The concatenated code, shader and all writes have
// pinned lengths and a digest. No path, offset or length comes from a receipt.
// The caller still compares the complete reconstruction, including PE headers,
// padding, state, menu and all original bytes. Installation always needs the
// separately approved archive, including its compiler and renderer.
struct Recovery {
    length: usize,
    digest: &'static str,
    spans: &'static [(usize,usize)],
}
include!("recovery.in");

fn installed_profile(target: &mut [u8], installed: &[u8], previous: bool) -> Result<Vec<u8>> {
    let pin = if previous { PRIOR } else { CURRENT };
    let first = match installed.get(0x86) {
        Some(13) => 10,
        Some(15) => 12,
        _ => return Err("Unknown installed wheel layout.".into()),
    };
    let offset = n(installed, 0x188 + 40 * first + 20);
    let code = installed.get(offset..offset + pin.length).ok_or("Truncated wheel layout")?;
    let mut check = code.to_vec();
    for &(at, len) in pin.spans {
        check.extend_from_slice(installed.get(at..at + len).ok_or("Truncated profile")?);
    }
    if hex(&check) != pin.digest {
        return Err("Installed wheel profile differs from the reviewed release. No changes made.".into());
    }
    for &(at, len) in pin.spans {
        target[at..at + len].copy_from_slice(&installed[at..at + len]);
    }
    Ok(code.to_vec())
}


type Files = std::collections::BTreeMap<String, Vec<u8>>;
fn payload(root: &Path) -> Result<Files> {
    let bytes = read(&path(root), LIMIT)?;
    if hex(&bytes) != approved() {
        return Err(
            "Installed package changed. Recover the reviewed archive before continuing.".into(),
        );
    }
    Ok(modfile::pack::reviewed_members(&bytes)?)
}
fn package(root: &Path) -> Result<(Value, Vec<u8>, String)> {
    let raw = payload(root)?
        .remove("profile.gtmod")
        .ok_or("Missing compatibility profile")?;
    if hex(&raw) != profile() {
        return Err("Unexpected compatibility profile".into());
    }
    let mut files = modfile::pack::event_members(&raw)?;
    let m: Value =
        serde_json::from_slice(&files.remove("manifest.json").ok_or("Missing manifest")?)?;
    if m["id"] != "gt99.manager.rims"
        || m["original"] != STOCK
        || m["events"] != compatibility::PATCHED
        || m["target"] != "windows-0.9.3"
        || m["capability"] != "gtauto.rims/3"
    {
        return Err("Wrong rim package version".into());
    }
    Ok((
        m,
        files.remove("hooks.bin").ok_or("Missing shop")?,
        String::from_utf8(files.remove("wheel.wgsl").ok_or("Missing wheel shader")?)?,
    ))
}
pub fn stock_path(root: &Path) -> PathBuf {
    let shared = root.join("EVENTS/GT99LAB/game.093.original");
    if shared.exists() {
        shared
    } else {
        root.join("RIMS/game.093.original")
    }
}
// Inspect components in memory during planning. Only explicit Apply may
// materialize and launch the compiler, under an exclusive staging directory.
fn components(root: &Path) -> Result<(Vec<u8>, Vec<u8>)> {
    let (m, _, _) = package(root)?;
    let mut members = payload(root)?;
    let compiler = members
        .remove("catalog.exe")
        .ok_or("Missing catalogue compiler")?;
    let dll = members.remove("rims03.dll").ok_or("Missing renderer")?;
    if m["renderer"] != hex(&dll) || m["compiler"] != hex(&compiler) {
        return Err("Reviewed component mismatch".into());
    }
    Ok((compiler, dll))
}
struct Tool(PathBuf);
impl Drop for Tool {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        if let Some(d) = self.0.parent() {
            let _ = fs::remove_dir(d);
        }
    }
}
impl Tool {
    fn stage(home: &Path, bytes: &[u8]) -> Result<Self> {
        let dir = home.join(format!("build-{}", std::process::id()));
        absent(&dir)?;
        fs::create_dir(&dir)?;
        let tool = Self(dir.join("catalog.exe"));
        put(&tool.0, bytes)?;
        verify(&tool.0, &hex(bytes))?;
        Ok(tool)
    }
}
fn checked_base(root: &Path, digest: &str) -> Result<Vec<u8>> {
    let b = read(&stock_path(root), 60_000_000)?;
    if hex(&b) != STOCK {
        return Err("Stock backup is damaged. Keep recovery files.".into());
    }
    match digest {
        STOCK => Ok(b),
        compatibility::PATCHED => compatibility::build(b),
        _ => Err("Unsupported base. Restore earlier support first.".into()),
    }
}
pub fn ensure_stock(root: &Path, stock: &[u8]) -> Result<()> {
    if hex(stock) != STOCK {
        return Err("Expected verified retail stock.".into());
    }
    let home = root.join("EVENTS/GT99LAB");
    guard(&home)?;
    fs::create_dir_all(&home)?;
    let backup = home.join("game.093.original");
    let ledger = home.join("progress-ids.txt");
    if !backup.try_exists()? && !ledger.try_exists()? {
        if fs::read_dir(&home)?
            .filter_map(|e| e.ok())
            .any(|e| e.path().extension().is_some_and(|v| v == "installed"))
        {
            return Err("Existing Events history missing. Recover it first.".into());
        }
        put(&ledger, b"GT99LAB/1\n")?;
    }
    let old = root.join("RIMS/game.093.original");
    if !backup.try_exists()?
        && old.try_exists()?
        && root.join("RIMS/manager-v1").is_file()
        && read(&root.join("RIMS/manager-v1"), 100)? == b"GT99 manager / rims / 1"
    {
        verify(&old, STOCK)?;
        publish_legacy(&old, &backup)?;
        return verify(&backup, STOCK);
    }
    put(&backup, stock)
}
fn publish_legacy(old: &Path, next: &Path) -> Result<()> {
    super::publish(old, next)
}
fn construct(root: &Path, b: Vec<u8>, slot: usize, table: Vec<u8>) -> Result<Vec<u8>> {
    construct_version(root, b, slot, table, false, None)
}
fn construct_version(
    root: &Path,
    mut b: Vec<u8>,
    slot: usize,
    mut table: Vec<u8>,
    previous: bool,
    installed: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let base = hex(&b);
    if !matches!(base.as_str(), STOCK | compatibility::PATCHED)
        || table.len() < 128 || table.len() > 170_000_000 || slot > 1 {
        return Err("Unexpected rim build inputs".into());
    }
    let code = if let Some(active) = installed {
        installed_profile(&mut b, active, previous)?
    } else {
    let (manifest, mut code, body) = package(root)?;
    // The display-only extensions append to the pinned private.3 hook image.
    // Recreate exactly that version for verification and rollback.
    if previous {
        code.truncate(5898);
        if hex(&code) != "676d49e3ab9fcaea164e2cd925dfc10696402c5a33e43aa7fd502af83c8f946a" {
            return Err("Previous renderer profile mismatch".into());
        }
    }
    if !(4097..=8192).contains(&code.len()) {return Err("Unexpected shop size".into())}
    // Only a shop definition is mounted. Car and texture IDs stay original.
    if &b[0x2dce66b - 0x1a00..0x2dce66b - 0x1a00 + 16] != b"gt2-classic-cars" {
        return Err("Unexpected GT2 loader".into());
    }
    let start = 0x30d4799 - 0x1a00;
    let wg = std::str::from_utf8(&b[start..start + 0x526c])?;
    if !wg.starts_with("// engine-render:") || wg.matches("    return o;").count() != 1 {
        return Err("Unexpected retail shader".into());
    }
    let text = wg.replace("    return o;", &(body + "    return o;"));
    let text = text
        .split_inclusive('\n')
        .map(|l| {
            if let Some((a, _)) = l.split_once("//") {
                a.to_string() + if l.ends_with('\n') { "\n" } else { "" }
            } else {
                l.to_owned()
            }
        })
        .collect::<String>();
    if text.len() > wg.len() {
        return Err("Shader exceeds capacity".into());
    }
    b[start..start + 0x526c].fill(b' ');
    b[start..start + text.len()].copy_from_slice(text.as_bytes());
    for pair in manifest["writes"]
        .as_array()
        .ok_or("Missing patch layout")?
        .iter()
        .chain(
            manifest["display"]
                .as_array()
                .ok_or("Missing display profile")?
                .iter()
                .filter(|_| !previous),
        )
    {
        let at = pair[0].as_u64().ok_or("Invalid entry")? as usize;
        let v = pair[1].as_str().ok_or("Missing bytes")?;
        for i in (0..v.len()).step_by(2) {
            b[at + i / 2] = u8::from_str_radix(&v[i..i + 2], 16)?;
        }
    }
    code
    };
    let hint = b"Game    X Maker    Y A-Z";
    let h = POSITION + 12288 + table.len() - 0x183d741;
    b[0x183d73a - 0xc00..0x183d73d - 0xc00].copy_from_slice(&[0x48, 0x8d, 5]);
    set(&mut b, 0x183d73d - 0xc00, h);
    set(&mut b, 0x183d74e - 0xc00, hint.len());
    table.extend_from_slice(hint);
    let mut state = vec![0u8; 32];
    state[..4].copy_from_slice(&table[4..8]);

    state[12] = slot as u8;
    let first = if base == STOCK { 9 } else { 12 };
    if b[0x86] != first as u8 || n(&b, 0xd0) > POSITION {
        return Err("Retail layout changed".into());
    }
    let first = if base == STOCK {
        // Match the address of the reviewed combined image. PE sections must
        // be adjacent. Reserve only virtual space on a game without Events.
        let start = n(&b, 0xd0);
        let at = 0x188 + 40 * first;
        if start != 0x3673000 || b[at..at + 40].iter().any(|&x| x != 0) {
            return Err("Unexpected stock layout".into());
        }
        b[at..at + 5].copy_from_slice(b".rpad");
        set(&mut b, at + 8, POSITION - start);
        set(&mut b, at + 12, start);
        set(&mut b, at + 36, 0x42000080);
        b[0x86] += 1;
        first + 1
    } else {
        first
    };
    b[0x86] += 3;
    let end = POSITION + 12288 + table.len().next_multiple_of(4096);
    set(&mut b, 0xd0, end);
    set(&mut b, 0xd8, 0);
    for (j, (name, data, flags)) in [
        (".wheel", code, 0x60000020),
        (".wview", state, 0xc0000040),
        (".wlabels", table, 0x40000040),
    ]
    .into_iter()
    .enumerate()
    {
        let head = 0x188 + 40 * (first + j);
        let begin = b.len();
        let size = data.len().next_multiple_of(512);
        if b[head..head + 40].iter().any(|&c| c != 0) {
            return Err("No room for the shop header".into());
        }
        b[head..head + name.len()].copy_from_slice(name.as_bytes());
        for (off, num) in [
            (8, data.len()),
            (12, POSITION + [0, 8192, 12288][j]),
            (16, size),
            (20, begin),
            (36, flags),
        ] {
            set(&mut b, head + off, num)
        }
        let p = 0x9c + 4 * j.min(1);
        let total = n(&b, p) + size;
        set(&mut b, p, total);
        b.extend(data);
        b.resize(begin + size, 0);
    }
    Ok(b)
}
fn receipt(root: &Path, hash: &str) -> PathBuf {
    root.join("RIMS").join(format!("{hash}.json"))
}
fn menu<'a>(image: &'a [u8], base: &str) -> Result<&'a [u8]> {
    let header = 0x188 + 40 * (if base == STOCK { 12 } else { 14 });
    let start = n(image, header + 20);
    let size = n(image, header + 8);
    let data = image.get(start..start + size).ok_or("Bad rim index")?;
    let table = data
        .strip_suffix(b"Game    X Maker    Y A-Z")
        .ok_or("Missing menu data")?;
    Ok(table)
}
pub fn info(root: &Path, image: &[u8]) -> Result<Value> {
    let hash = hex(image);
    if matches!(
        hash.as_str(),
        STOCK | compatibility::PATCHED | compatibility::FIRST_PATCH | INSTALLED
    ) {
        return Ok(json!({"base":hash,"active":false}));
    }
    let record=read(&receipt(root,&hash),8192).map_err(|_|"Unsupported game.exe. For private.1 or .2 use its matching manager to remove the patch first. For later versions recover the matching receipt.")?;
    let r: Value = serde_json::from_slice(&record)?;
    let slot = r["slot"]
        .as_u64()
        .filter(|s| *s <= 1)
        .ok_or("Bad rim receipt")? as usize;
    let base = r["base"].as_str().ok_or("Missing original fingerprint")?;
    if (r["package"] != profile()
        && r["package"] != PREVIOUS
        && r["package"] != FOUR
        && r["package"] != FIVE
        && r["package"] != STANDALONE
        && r["package"] != SIX)
        || r["active"] != true
        || image.len() < SIZE
    {
        return Err("Use the matching manager to turn off your previous Rims preview before upgrading. Check your original receipt".into());
    }
    let table = menu(image, base)?;
    if !table.ends_with(&serde_json::to_vec(&r["mounts"])?) {
        return Err("Rim receipt does not match this menu.".into());
    }
    // Per command only. A changed image or receipt always requires full reconstruction.
    // Original and mount hashes are verified independently at each publication.
    thread_local! {static VERIFIED: std::cell::RefCell<Option<(PathBuf,String,String)>>=const{std::cell::RefCell::new(None)};}
    let key = (root.to_owned(), hash.clone(), hex(&record));
    if !VERIFIED.with(|v| v.borrow().as_ref() == Some(&key))
        && construct_version(
            root,
            checked_base(root, base)?,
            slot,
            table.to_vec(),
            r["package"] == PREVIOUS,
            Some(image),
        )? != image
    {
        return Err("Rim support has been modified. The game was not changed.".into());
    }
    VERIFIED.with(|v| *v.borrow_mut() = Some(key));
    let mut r = r;
    if let Ok(bytes) = read(&root.join("RIMS/content.json"), 8192) {
        if let Ok(current) = serde_json::from_slice::<Value>(&bytes) {
            if current["image"] == hash || current["peer"] == hash {
                r["stamp"] = current["stamp"].clone();
                r["donors"] = current["donors"].clone();
            }
        }
    }
    Ok(r)
}
pub fn state(root: &Path) -> Result<Value> {
    info(root, &wings::base(root)?)
}
pub fn original(root: &Path) -> Result<PathBuf> {
    let state = state(root)?;
    if fingerprint_of(root, &state)? != STOCK || state["active"] == true || wings::active(root)? {
        Ok(stock_path(root))
    } else {
        Ok(root.join("game.exe"))
    }
}
fn stamp(root: &Path) -> Result<Value> {
    let mut stamps = vec![];
    for t in 1..=4 {
        let dir = root.join(format!("content/gt{t}/gt{t}"));
        let p = dir.join("index.ovi");
        guard(&p)?;
        if p.try_exists()? {
            let m = p.metadata()?;
            if !m.is_file() || m.len() > 67108864 {
                return Err(format!("Unsupported GT{t} index").into());
            }
            stamps.push(json!([
                m.len(),
                m.modified()?
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
                    .to_string()
            ]));
        } else if dir.try_exists()? || t == 2 {
            return Err(format!("Finish installing GT{t} in GT99 first.").into());
        } else {
            stamps.push(Value::Null)
        }
    }
    // GT Auto resolves part kinds from the sibling meta volume.
    let meta = root.join("content/gt2/meta/index.ovi");
    guard(&meta)?;
    let m = meta
        .metadata()
        .map_err(|_| "The GT2 shop definitions are missing. Repair GT2 first.")?;
    stamps.push(json!([
        m.len(),
        m.modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
            .to_string()
    ]));
    Ok(json!(stamps))
}
pub fn stale(root: &Path, r: &Value) -> bool {
    r["active"] == true
        && (r["package"] != profile()
            || stamp(root).map_or(true, |s| s != r["stamp"])
            || !folder(root, 1).join("index.ovi").is_file()
            || !folder(root, 2).join("rims03.dll").is_file()
            || !folder(root, 2).join("faces.bin").is_file()
            || !folder(root, 2).join("index.bin").is_file()
            || r["files"].as_array().is_none_or(|files| {
                files.iter().any(|name| {
                    name.as_str().is_none_or(|n| {
                        !n.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
                            || !root.join("RIMS/designs").join(n).is_file()
                    })
                })
            }))
}
fn check_dir(dir: &Path) -> Result<()> {
    guard(dir)?;
    for child in fs::read_dir(dir)? {
        let p = child?.path();
        guard(&p)?;
        if p.is_dir() {
            check_dir(&p)?
        } else if !p.is_file() {
            return Err("Non-regular game content".into());
        }
    }
    Ok(())
}
// Retail's folder installer marks car editions explicitly in Origin.
// These are recipients, not new numbered donor slots. Ignore only these
// rows when deciding whether a changed title needs a design refresh.
fn donor_stamp(root: &Path, stamps: &Value) -> Result<Value> {
    use ovol::models::{container::kind::Kind, records::origin::Origin};
    let mut all = Vec::new();
    for t in 1..=4 {
        if stamps[t - 1].is_null() {
            all.push(Value::Null);
            continue;
        }
        let dir = root.join(format!("content/gt{t}/gt{t}"));
        let v = ovol::io::Volume::open(&dir)?;
        if v.rebuilt.is_some() {
            return Err(format!("Repair GT{t} before enabling Rims.").into());
        }
        let idx = &v.index;
        let mut variants = std::collections::BTreeSet::new();
        for i in 0..idx.len() {
            let row = idx.row(i);
            if row.kind != Kind::Origin.tag() {
                continue;
            }
            let id = idx.id(row.id);
            if !id.contains('~') {
                continue;
            }
            if let Ok(o) = v.read_record_row::<Origin>(&row)
                && o.made_by
                    .iter()
                    .any(|s| s.settings.iter().any(|(k, _)| k == "folder"))
            {
                variants.insert(row.id);
            }
        }
        let mut bytes = Vec::new();
        for i in 0..idx.len() {
            let row = idx.row(i);
            if variants.contains(&row.id)
                || ![
                    Kind::Car,
                    Kind::TexSet,
                    Kind::Gt2Classic,
                    Kind::Origin,
                    Kind::Source,
                ]
                .iter()
                .any(|k| k.tag() == row.kind)
            {
                continue;
            }
            let id = idx.id(row.id);
            bytes.extend_from_slice(&(id.len() as u32).to_le_bytes());
            bytes.extend_from_slice(id.as_bytes());
            for n in [row.kind, row.sub, row.kind_version] {
                bytes.extend_from_slice(&n.to_le_bytes())
            }
            bytes.extend_from_slice(&row.sha_unpacked)
        }
        all.push(json!(hex(&bytes)))
    }
    all.push(stamps[4].clone());
    Ok(json!(all))
}
fn remember(home: &Path, image: &str, stamp: &Value, donors: &Value) -> Result<()> {
    remember_pair(home, image, stamp, donors, None)
}
fn remember_pair(
    home: &Path,
    image: &str,
    stamp: &Value,
    donors: &Value,
    peer: Option<&str>,
) -> Result<()> {
    let stamp_file = home.join("content.json");
    let tmp = home.join(format!("content-{}.tmp", std::process::id()));
    absent(&tmp)?;
    guard(&stamp_file)?;
    put(
        &tmp,
        &serde_json::to_vec(&json!({"image":image,"stamp":stamp,"donors":donors,"peer":peer}))?,
    )?;
    fs::rename(tmp, stamp_file)?;
    Ok(())
}
pub fn estimate(root: &Path, r: &Value) -> Result<(Vec<String>, i64, i64, i64)> {
    let stamps = stamp(root)?;
    let cfg = root.join("game.cfg");
    if cfg.try_exists()?
        && std::str::from_utf8(&read(&cfg, 1 << 20)?)?
            .lines()
            .any(|l| {
                l.split_once('=')
                    .is_some_and(|(k, _)| k.trim() == "ovol_root")
            })
    {
        return Err("Custom content paths are unsupported by this shop.".into());
    }
    verify_slots(root, &r["mounts"])?;
    let (compiler, dll) = components(root)?;
    let renderer = dll.len() as i64;
    let mut check = r.clone();
    check["package"] = json!(profile());
    let temporary = if r["active"] == true && !stale(root, &check) {
        0
    } else {
        compiler.len() as i64
    };
    if r["active"] == true && r["stamp"] != stamps && r["donors"] == donor_stamp(root, &stamps)? {
        let mut updated = r.clone();
        updated["stamp"] = stamps.clone();
        if !stale(root, &updated) {
            return Ok((vec![], 0, renderer, temporary));
        }
    }
    let mut missing = vec![];
    let mut size = 0;
    for t in 1..=4 {
        if stamps[t - 1].is_null() {
            continue;
        }
        let idx = root.join(format!("content/gt{t}/gt{t}/index.ovi"));
        let key = hex(&read(&idx, 64 << 20)?);
        let p = root.join(format!("RIMS/designs/gt{t}-{key}.bin"));
        let sha = p.with_extension("bin.sha256");
        if p.try_exists()? && sha.try_exists()? {
            if read(&sha, 64)? != hex(&read(&p, 128 << 20)?).as_bytes() {
                return Err("Design cache failed verification.".into());
            }
        } else {
            missing.push(format!("GT{t}"));
            size += [416620, 1361745, 1261885, 11157623][t - 1];
        }
    }
    Ok((missing, size, renderer, temporary))
}
fn compile_title(exe: &Path, root: &Path, t: usize, tmp: &Path, dir: &Path) -> Result<()> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let mut child = Command::new(exe)
        .arg("compile")
        .arg(root.join("content"))
        .arg(t.to_string())
        .arg(tmp)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let run = (|| -> Result<()> {
        for line in BufReader::new(child.stdout.take().ok_or("Missing progress stream")?).lines() {
            let line = line?;
            if line.starts_with("GT") {
                packages::progress(&line)?;
            }
        }
        if !child.wait()?.success() {
            return Err(format!("GT{t} preparation failed. Check the installed title.").into());
        }
        Ok(())
    })();
    if run.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        if tmp.is_file() {
            guard(tmp)?;
            fs::remove_file(tmp)?
        }
    }
    run
}
fn cache(root: &Path, exe: &Path, stamps: &Value) -> Result<Vec<PathBuf>> {
    let dir = root.join("RIMS/designs");
    guard(&dir)?;
    fs::create_dir_all(&dir)?;
    let mut inputs = vec![];
    for t in 1..=4 {
        if stamps[t - 1].is_null() {
            continue;
        }
        let vol = root.join(format!("content/gt{t}/gt{t}"));
        let key = hex(&read(&vol.join("index.ovi"), 64 << 20)?);
        let path = dir.join(format!("gt{t}-{key}.bin"));
        let sha = path.with_extension("bin.sha256");
        guard(&path)?;
        guard(&sha)?;
        if !(path.try_exists()?
            && sha.try_exists()?
            && read(&sha, 64)? == hex(&read(&path, 128 << 20)?).as_bytes())
        {
            if path.try_exists()? || sha.try_exists()? {
                return Err("Incomplete rim cache. Turn Rims off and move the damaged pair out of RIMS/designs before retrying.".into());
            }
            check_dir(&vol)?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            absent(&tmp)?;
            packages::progress(&format!("Preparing GT{t} designs…"))?;
            compile_title(exe, root, t, &tmp, &dir)?;
            let hash = hex(&read(&tmp, 128 << 20)?);
            fs::rename(tmp, &path)?;
            put(&sha, hash.as_bytes())?;
        }
        inputs.push(path);
    }
    Ok(inputs)
}
fn clear_owned(folder: &Path) -> Result<()> {
    // No recursive delete of a directory merely because it has a reserved name.
    // Only remove a tree whose exact file list and digests we recorded.
    let files = folder.join("generated.json");
    let expected: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&read(&files, 8 << 20)?)?;
    if snapshot(folder)? != expected {
        return Err("Local rim data has changed. Keep a copy of the installation and check the affected folder.".into());
    }
    for name in expected.keys() {
        fs::remove_file(folder.join(name))?;
    }
    fs::remove_file(files)?;
    fn empty(p: &Path) -> Result<()> {
        guard(p)?;
        for child in fs::read_dir(p)? {
            empty(&child?.path())?
        }
        fs::remove_dir(p)?;
        Ok(())
    }
    empty(folder)
}
fn snapshot(folder: &Path) -> Result<std::collections::BTreeMap<String, String>> {
    let mut dirs = vec![folder.to_owned()];
    let mut files = std::collections::BTreeMap::new();
    while let Some(dir) = dirs.pop() {
        guard(&dir)?;
        for p in fs::read_dir(dir)? {
            let path = p?.path();
            guard(&path)?;
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path == folder.join("generated.json") {
                continue;
            }
            let name = path
                .strip_prefix(folder)?
                .to_str()
                .ok_or("Unexpected file name")?
                .to_string();
            files.insert(name, hex(&read(&path, 1 << 30)?));
        }
    }
    Ok(files)
}
// One native shop database and one manager-controlled renderer folder.
// A transaction never writes a recipient model, texture set or car ID list.
const TARGETS: [&str; 2] = ["content/gt2/gtl", "RIMS/renderer"];
const STAGED: [&str; 2] = ["gt2/gtl", "renderer"];
fn folder(root: &Path, t: usize) -> PathBuf {
    root.join(TARGETS[t - 1])
}
fn validate_volume(dir: &Path, expected: &Value) -> Result<()> {
    guard(dir)?;
    let m = read(&dir.join("generated.json"), 8 << 20)?;
    if expected.as_str() != Some(hex(&m).as_str()) || serde_json::to_vec(&snapshot(dir)?)? != m {
        return Err(format!("Keep {} intact. Rim data has changed.", dir.display()).into());
    }
    Ok(())
}
fn verify_slots(root: &Path, old: &Value) -> Result<()> {
    for i in 0..TARGETS.len() {
        let dir = folder(root, i + 1);
        guard(&dir)?;
        if dir.try_exists()? {
            if old[i].is_null() {
                return Err(format!(
                    "{} already exists. This version needs both RIMS/renderer and content/gt2/gtl free. No files replaced.",
                    dir.display()
                )
                .into());
            }
            validate_volume(&dir, &old[i])?;
        }
    }
    Ok(())
}
fn pending(root: &Path) -> PathBuf {
    root.join("RIMS/volume-change.json")
}
fn retired(root: &Path, i: usize) -> PathBuf {
    root.join(format!("RIMS/old-gt{}", i + 1))
}
// The executable is the commit point. Recovery after an interrupted install
// can only use recorded, verified folders at fixed locations.
fn recover(root: &Path) -> Result<()> {
    let journal = pending(root);
    guard(&journal)?;
    if !journal.try_exists()? {
        return Ok(());
    }
    let j: Value = serde_json::from_slice(&read(&journal, 4096)?)?;
    if j["version"] != 3 {
        return Err("Finish recovery with the previous Rims manager first.".into());
    }
    let digest = hex(&wings::base(root)?);
    let done = j["after"] == digest;
    if !done && j["before"] != digest {
        return Err(
            "Game changed during rim installation. Preserve RIMS and recover the previous image."
                .into(),
        );
    }
    for i in 0..TARGETS.len() {
        if j["new"][i] == j["old"][i] {
            continue;
        }
        let saved = retired(root, i);
        let live = folder(root, i + 1);
        guard(&saved)?;
        guard(&live)?;
        let has = saved.try_exists()?;
        if done {
            if has {
                validate_volume(&saved, &j["old"][i])?;
                clear_owned(&saved)?;
            }
        } else {
            if (has || !j["was"][i].as_bool().ok_or("Incomplete rim journal")?)
                && live.try_exists()?
            {
                validate_volume(&live, &j["new"][i])?;
                clear_owned(&live)?;
            }
            if has {
                validate_volume(&saved, &j["old"][i])?;
                fs::rename(saved, live)?;
            }
        }
    }
    fs::remove_file(journal)?;
    Ok(())
}
fn publish(
    root: &Path,
    previous: &str,
    next: &[u8],
    prior: &Value,
    new: &Value,
    temp: &Path,
) -> Result<()> {
    library::idle(root)?;
    if hex(&wings::base(root)?)!=previous{return Err("Game changed before publication".into());}
    verify_slots(root, prior)?;
    packages::space(root, next.len() as u64)?;
    let mut was = vec![];
    for i in 0..TARGETS.len() {
        absent(&retired(root, i))?;
        was.push(folder(root, i + 1).try_exists()?);
    }
    let j =
        json!({"version":3,"before":previous,"after":hex(next),"old":prior,"new":new,"was":was});
    put(&pending(root), &serde_json::to_vec(&j)?)?;
    let result = (|| -> Result<()> {
        for i in 0..TARGETS.len() {
            let live = folder(root, i + 1);
            if prior[i] == new[i] {
                continue;
            }
            if was[i] {
                fs::rename(&live, retired(root, i))?;
            }
            if !new[i].is_null() {
                absent(&live)?;
                fs::rename(temp.join(STAGED[i]), live)?;
            }
        }
        transaction::commit(root, previous, next)
    })();
    recover(root)?;
    result
}
fn lock_shop(root: &Path) -> Result<fs::File> {
    let home = root.join("RIMS");
    guard(&home.join("sync.lock"))?;
    let _lock = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .share_mode(0)
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(home.join("sync.lock"))?
    };
    recover(root)?;
    Ok(_lock)
}

// Events acquires its sync lock first. Rim-only operations never request
// that lock. Hold both through image verification and the final rename.
pub fn lock_if_present(root: &Path) -> Result<Option<fs::File>> {
    let home = root.join("RIMS");
    guard(&home)?;
    if !home.join("manager-v1").try_exists()? {
        return Ok(None);
    }
    if read(&home.join("manager-v1"), 100)? != b"GT99 manager / rims / 1" {
        return Err("Unrecognized RIMS folder. No changes made.".into());
    }
    Ok(Some(lock_shop(root)?))
}

// Use the table from a byte-for-byte reconstructed, verified active image.
// Only the supported base changes. Keep the same slot, labels, mounted
// content, design files and portable wheel numbers. Never call the compiler.
pub fn switch_base(root: &Path, current: &[u8], next: Vec<u8>, remove_all: bool) -> Result<()> {
    let mut r = info(root, current)?;
    if r["active"] != true {
        return Err("Rims changed during review. Refresh first.".into());
    }
    let previous = hex(current);
    let base = hex(&next);
    if remove_all {
        if base != STOCK {
            return Err("Original game required for restore".into());
        }
        return publish(root, &previous, &next, &r["mounts"], &Value::Null, root);
    }
    if !matches!(base.as_str(), STOCK | compatibility::PATCHED) {
        return Err("Unsupported base.".into());
    }
    for (i, _) in TARGETS.iter().enumerate() {
        validate_volume(&folder(root, i + 1), &r["mounts"][i])?;
    }
    let table = menu(current, r["base"].as_str().ok_or("Missing rim base")?)?;
    let home = root.join("RIMS");

    let combined = construct_version(
        root,
        next,
        r["slot"].as_u64().unwrap() as usize,
        table.to_vec(),
        r["package"] == PREVIOUS,
        Some(current),
    )?;
    let sum = hex(&combined);
    let stamp = r["stamp"].take();
    let donors = r["donors"].take();
    let record = json!({"active":true,"slot":r["slot"],"package":r["package"],
                        "base":base,"mounts":r["mounts"],"files":r["files"]});
    put(&receipt(root, &sum), &serde_json::to_vec(&record)?)?;
    // The stamp is valid for either image, even after a failed rename or
    // reverse transition on event publication failure. No mount changes.
    remember_pair(&home, &sum, &stamp, &donors, Some(&previous))?;
    transaction::commit(root, &previous, &combined)
}

pub fn remove(root: &Path) -> Result<()> {
    let old = wings::base(root)?;
    let r = info(root, &old)?;
    if r["active"] != true {
        return Err("Rims are already off".into());
    }
    let original = checked_base(root, r["base"].as_str().unwrap())?;
    publish(
        root,
        &hex(&old),
        &original,
        &r["mounts"],
        &Value::Null,
        root,
    )?;
    println!("Rims disabled. Previous game restored. Saves unchanged.");
    Ok(())
}
fn upgrade_renderer(root: &Path, active: &[u8], r: &Value, dll: &[u8]) -> Result<()> {
    let home = root.join("RIMS");
    let renderer = folder(root, 2);
    let prior = if r["package"] == STANDALONE {
        STANDALONE_DLL
    } else if r["package"] == SIX {
        SIX_DLL
    } else if r["package"] == FIVE {
        FIVE_DLL
    } else if r["package"] == FOUR {
        FOUR_DLL
    } else {
        PREVIOUS_DLL
    };
    verify(&renderer.join("rims03.dll"), prior)?;
    let temp = home.join(format!("upgrade-{}", std::process::id()));
    absent(&temp)?;
    fs::create_dir(&temp)?;
    let result = (|| -> Result<()> {
        let dir = temp.join("renderer");
        fs::create_dir(&dir)?;
        for name in ["faces.bin", "index.bin"] {
            put(&dir.join(name), &read(&renderer.join(name), 16 << 20)?)?;
        }
        put(&dir.join("rims03.dll"), dll)?;
        let manifest = serde_json::to_vec(&snapshot(&dir)?)?;
        put(&dir.join("generated.json"), &manifest)?;
        let mounts = json!([r["mounts"][0], hex(&manifest)]);
        let base = r["base"].as_str().ok_or("Missing base")?;
        let slot = r["slot"].as_u64().ok_or("Missing slot")? as usize;
        let mut table = menu(active, base)?.to_vec();
        table.truncate(table.len() - serde_json::to_vec(&r["mounts"])?.len());
        table.extend(serde_json::to_vec(&mounts)?);
        let next = construct(root, checked_base(root, base)?, slot, table)?;
        let sum = hex(&next);
        let record = json!({"active":true,"slot":slot,"package":profile(),"base":base,"mounts":mounts,"files":r["files"]});
        put(&receipt(root, &sum), &serde_json::to_vec(&record)?)?;
        let before = hex(active);
        remember_pair(&home, &sum, &r["stamp"], &r["donors"], Some(&before))?;
        publish(root, &before, &next, &r["mounts"], &mounts, &temp)?;
        println!("Rim renderer upgraded. Existing designs retained.");
        Ok(())
    })();
    if temp.is_dir() {
        check_dir(&temp)?;
        fs::remove_dir_all(&temp)?;
    }
    result
}

pub fn change(root: &Path, mode: &str) -> Result<()> {
    library::idle(root)?;
    let home = root.join("RIMS");
    guard(&home)?;
    let signature = home.join("manager-v1");
    if !home.try_exists()? {
        if mode != "install" {
            return Err("No rim installation.".into());
        }
        fs::create_dir(&home)?;
        put(&signature, b"GT99 manager / rims / 1")?;
    }
    if read(&signature, 100)? != b"GT99 manager / rims / 1" {
        return Err("Unrecognized RIMS folder. No changes made.".into());
    }
    let _lock = lock_shop(root)?;
    if mode == "remove" {
        return remove(root);
    }
    let active = wings::base(root)?;
    let old = hex(&active);
    let r = info(root, &active)?;
    let on = r["active"] == true;
    if on != (mode == "refresh") {
        return Err("The rim shop changed. Refresh the manager first.".into());
    }
    let base = fingerprint_of(root, &r)?;
    if base == compatibility::PATCHED {
        reader_of(root, &base)?;
    }
    if !matches!(base.as_str(), STOCK | compatibility::PATCHED) {
        return Err("Upgrade to Events 1.1 before adding rims.".into());
    }
    let cfg = root.join("game.cfg");
    guard(&cfg)?;
    if cfg.try_exists()?
        && std::str::from_utf8(&read(&cfg, 1 << 20)?)?
            .lines()
            .any(|l| {
                l.split_once('=')
                    .is_some_and(|(k, _)| k.trim() == "ovol_root")
            })
    {
        return Err("Custom ovol_root settings cannot be used with this rim shop.".into());
    }
    let stamps = stamp(root)?;
    let slot = if on {
        1 - r["slot"].as_u64().unwrap() as usize
    } else {
        0
    };
    verify_slots(root, &r["mounts"])?;
    let (compiler_bytes, dll) = components(root)?;
    // Carry the verified menu and unchanged mounted shop across a renderer
    // update. The journal only replaces the small renderer folder.
    if on
        && (r["package"] == PREVIOUS
            || r["package"] == FOUR
            || r["package"] == FIVE
            || r["package"] == STANDALONE
            || r["package"] == SIX)
    {
        let mut same = r.clone();
        same["package"] = json!(profile());
        if !stale(root, &same) {
            return upgrade_renderer(root, &active, &r, &dll);
        }
    }
    let donors = donor_stamp(root, &stamps)?;
    if on
        && r["donors"] == donors
        && stamps != r["stamp"]
        && STAGED
            .iter()
            .enumerate()
            .all(|(i, _)| folder(root, i + 1).is_dir())
    {
        let mut updated = r.clone();
        updated["stamp"] = stamps.clone();
        if !stale(root, &updated) {
            remember(&home, &old, &stamps, &donors)?;
            println!("Installed cars checked. Rim designs have not changed.");
            return Ok(());
        }
    }
    let tool = Tool::stage(&home, &compiler_bytes)?;
    let compiler = &tool.0;
    let inputs = cache(root, compiler, &stamps)?;
    packages::progress("Verifying completed catalogues…")?;
    let temp = home.join(format!("stage-{}", std::process::id()));
    absent(&temp)?;
    fs::create_dir(&temp)?;
    let transaction = (|| -> Result<()> {
        packages::progress("Assembling the shop and verifying generated files…")?;
        let result = Command::new(&compiler)
            .arg("assemble")
            .arg(root)
            .arg(&temp)
            .args(&inputs)
            .current_dir(&temp)
            .output()?;
        if !result.status.success() {
            return Err(format!(
                "Could not prepare rim designs. {}",
                String::from_utf8_lossy(&result.stderr)
                    .lines()
                    .rev()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" ")
            )
            .into());
        }
        let mut table = read(&temp.join("list.dat"), 170_000_000)?;
        put(&temp.join("renderer/rims03.dll"), &dll)?;
        let mut mounts = vec![];
        for name in STAGED {
            let dir = temp.join(name);
            let manifest = serde_json::to_vec(&snapshot(&dir)?)?;
            put(&dir.join("generated.json"), &manifest)?;
            mounts.push(json!(hex(&manifest)));
        }
        let mounts = json!(mounts);
        table.extend(serde_json::to_vec(&mounts)?);
        fs::remove_file(temp.join("list.dat"))?;
        let origin = if on {
            checked_base(root, &base)?
        } else {
            active
        };
        if base == STOCK {
            ensure_stock(root, &origin)?;
        }
        let next = construct(root, origin, slot, table)?;
        let sum = hex(&next);
        let record = json!({"active":true,"slot":slot,"package":profile(),"base":base,"mounts":mounts,"files":inputs.iter().map(|p|p.file_name().unwrap().to_string_lossy()).collect::<Vec<_>>()});
        put(&receipt(root, &sum), &serde_json::to_vec(&record)?)?;
        if stamps != stamp(root)? {
            return Err("Installed content changed. Refresh again.".into());
        }
        packages::space(root, next.len() as u64)?;
        packages::progress("Committing verified changes…")?;
        remember_pair(&home, &sum, &stamps, &donors, None)?;
        publish(root, &old, &next, &r["mounts"], &mounts, &temp)?;
        println!("{}", String::from_utf8_lossy(&result.stdout));
        Ok(())
    })();
    if temp.is_dir() {
        check_dir(&temp)?;
        fs::remove_dir_all(&temp)?
    }
    transaction
}
