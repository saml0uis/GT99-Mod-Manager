//! Read-only GT99LAB Stage 2 results. Signatures cover the decoded model
//! and shared tables. A catalogue listing alone never authorises a slot.
use super::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const INPUTS: [(&str, &str); 6] = [
    (
        "index.ndjson",
        "9504e0f6c9520a041e1a1b03ef70880b8bd6fe883a850d18fee7d45b7ce013e6",
    ),
    (
        "signatures.json",
        "b9191a07498421a252f7b9eddd10b57c35e0fb98ec90b8987021aa522bee81c2",
    ),
    (
        "gt1.ndjson",
        "1748c4844e399fd7657fc5f8705ee26aaf70983b085fdddb5362173499ed20f1",
    ),
    (
        "gt2.ndjson",
        "cf732f0af6ffb8477552163de9e9e641222c4b1751a70dd83912ccee630857e5",
    ),
    (
        "gt3.ndjson",
        "49a1f8b7f0d3e40cc7b7802ddc8910bf90424ccd4d4be10260603bc77ab5cff5",
    ),
    (
        "gt4.ndjson",
        "5968cd74e9a554ed04c79cdf8fdc35675ff78f84734a120a2b3b020c4e594072",
    ),
];

#[derive(Deserialize)]
struct Reference {
    original: String,
    classic: String,
    cars: BTreeMap<String, String>,
    paint: Vec<(String, String, Vec<u8>)>,
}
#[derive(Deserialize)]
struct Index {
    serials: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Header {
    fixed: Vec<(u32, Fixed)>,
    compounds: BTreeMap<String, Vec<String>>,
    #[serde(rename = "paintTargets")]
    paints: Vec<String>,
}
#[derive(Deserialize)]
pub struct Fixed {
    pub id: String,
    pub car: String,
    pub body: Option<String>,
    pub ps: u32,
    pub kg: u32,
    pub parts: Vec<String>,
    #[serde(default)]
    pub aero: [u32; 2],
}

#[derive(Deserialize)]
struct Row(
    u32,
    String,
    Option<String>,
    Option<[u16; 3]>,
    u32,
    Vec<(u8, String)>,
    Vec<String>,
    Vec<[u32; 6]>,
    Value,
    Value,
);
pub struct Model {
    pub grip: u32,
    pub class: String,
    pub style: String,
    pub body: Option<String>,
    pub conversion: [u16; 3],
    pub masses: Vec<(u8, String)>,
    pub motors: Vec<String>,
    pub matrix: Vec<[u32; 6]>,
    pub fixed: Vec<Fixed>,
    pub compounds: Vec<String>,
}
pub struct Db {
    pub serials: BTreeMap<String, String>,
    pub models: BTreeMap<String, Model>,
    reference: Reference,
    paints: BTreeSet<String>,
}
fn checked(raw: &[u8], hash: &str) -> Result<()> {
    if hex(raw) != hash {
        return Err("Measurement library is damaged or the wrong version. Unpack a fresh support folder.".into());
    }
    Ok(())
}
pub fn package(dir: &Path, dest: &Path) -> Result<()> {
    // Maintainer command. Only the six verified numerical tables can be packed.
    let mut encoder = zstd::stream::Encoder::new(Vec::new(), 9)?;
    for (file, hash) in INPUTS {
        let bytes = read(&dir.join(file), 5_000_000)?;
        checked(&bytes, hash)?;
        encoder.write_all(&(bytes.len() as u32).to_le_bytes())?;
        encoder.write_all(&bytes)?;
    }
    let data = encoder.finish()?;
    put(dest, &data)
}
fn load() -> Result<Db> {
    let packed = read(&env::current_exe()?.with_file_name("measurements.zst"), 4_000_000)
        .map_err(|e| format!("Missing or unreadable Stage 2 measurements. Restore support/measurements.zst. {e}"))?;
    let mut decoder = zstd::stream::read::Decoder::new(&packed[..])?.take(8_000_000);
    let mut next = |i: usize| -> Result<Vec<u8>> {
        let mut size = [0; 4];
        decoder.read_exact(&mut size)?;
        let n = u32::from_le_bytes(size) as usize;
        if n > 5_000_000 {
            return Err("Oversized measurements file.".into());
        }
        let mut raw = vec![0; n];
        decoder.read_exact(&mut raw)?;
        checked(&raw, INPUTS[i].1)?;
        Ok(raw)
    };
    let index: Index = serde_json::from_slice(&next(0)?)?;
    let reference: Reference = serde_json::from_slice(&next(1)?)?;
    if reference.original != STOCK {
        return Err("Wrong measurement generation.".into());
    }
    let mut db = Db {
        serials: index.serials,
        models: BTreeMap::new(),
        paints: BTreeSet::new(),
        reference,
    };
    let classes = include_str!("classes.txt")
        .lines()
        .map(|s| {
            let mut it = s.split('|');
            (it.next().unwrap(), (it.next().unwrap(), it.next().unwrap()))
        })
        .collect::<BTreeMap<_, _>>();
    for i in 2..6 {
        let buf = next(i)?;
        let mut lines = std::str::from_utf8(&buf)?.lines();
        let mut header: Header = serde_json::from_str(lines.next().ok_or("Missing measurement header")?)?;
        db.paints.extend(header.paints);
        for line in lines {
            let Row(_order, id, body, selector, grip, masses, motors, matrix, _stock, _fee) =
                serde_json::from_str(line)?;
            let compounds = header.compounds.remove(&id).unwrap_or_default();
            let (class, style) = classes.get(id.as_str()).ok_or("Missing model classification.")?;
            db.models.insert(
                id,
                Model {
                    grip,
                    class: class.to_string(),
                    style: style.to_string(),
                    body,
                    conversion: selector.unwrap_or_default(),
                    masses,
                    motors,
                    matrix,
                    compounds,
                    fixed: vec![],
                },
            );
        }
        for (_, fixed) in header.fixed {
            db.models
                .get_mut(&fixed.car)
                .ok_or("Unknown fixed model")?
                .fixed
                .push(fixed);
        }
    }
    Ok(db)
}
pub fn db() -> Result<&'static Db> {
    static DATA: OnceLock<std::result::Result<Db, String>> = OnceLock::new();
    DATA.get_or_init(|| load().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| e.clone().into())
}

impl Db {
    pub fn verify(&self, root: &Path, id: &str, base: Option<&str>) -> Result<content::FitSource> {
        if id.starts_with("gt2-") && content::classic(root)? != self.reference.classic {
            return Err("GT2 physics tables differ. A new measurement is required.".into());
        }
        let mut source = content::measured_source(root, id, base)?;
        if self.reference.cars.get(id) != Some(&source.signature) {
            return Err(format!(
                "No matching Stage 2 measurement for {id} in this installation. Use a matching model or a native field."
            )
            .into());
        }
        if let Some(base) = base {
            if let Some((_, _, codes)) = self.reference.paint.iter().find(|(c, b, _)| c == base && b == id) {
                if codes != &source.paints {
                    return Err(format!("Incompatible RM paint table for {id}.").into());
                }
            } else {
                source.paints.clear()
            }
        } else if !self.paints.contains(id) {
            source.paints.clear()
        }
        Ok(source)
    }
}
