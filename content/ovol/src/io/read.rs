//! Reading a v2 OVol. A read checks the stored bytes' XXH3: damaged data is an error for that item, never a
//! panic. Nothing here writes: an index that cannot be used is rebuilt in memory by scanning.

use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use super::lock::{InstallIncomplete, InstallState, install_state};
use super::{bad, scan};
use crate::compression::{unpack, unpack_range};
use crate::format::{IndexBuf, index_bytes, parse_file_header, parse_toc};
use crate::format::{sha256, xxh3};
use crate::io::read_at;
use crate::models::container::entry::{Entry, Read};
use crate::models::container::file::{FILE_HEADER, OvFile};
use crate::models::container::index::{INDEX_NAME, Row};
use crate::models::container::key::Key;
use crate::models::container::kind::Kind;
use crate::models::container::volume::VolumeName;
use crate::models::records::{
    Record, RecordError, car, catalog, codes, course, engine_sound, event, gt2_classic, insert, league, meta, origin,
    race_lines, texture, ui2d, used_lots,
};

/// A content file opened for reading: its header and TOC, and the open file.
#[derive(Debug)]
pub struct ContentFile {
    /// The header and TOC as read.
    pub info: OvFile,
    file: File,
}

impl ContentFile {
    /// Opens `path`: header and TOC read and checked.
    pub fn open(path: &Path) -> io::Result<ContentFile> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        if size < FILE_HEADER as u64 {
            return Err(bad(path, "not an OVol v2 content file (short)"));
        }
        let mut h = vec![0u8; FILE_HEADER];
        read_at(&file, &mut h, 0)?;
        let header = parse_file_header(&h, size).map_err(|e| bad(path, e))?;
        let len = usize::try_from(header.toc_len).map_err(|_| bad(path, "TOC past memory"))?;
        let mut toc = vec![0u8; len];
        read_at(&file, &mut toc, header.toc_offset)?;
        let entries = parse_toc(&toc, &header).map_err(|e| bad(path, e))?;
        Ok(ContentFile {
            info: OvFile {
                path: path.to_path_buf(),
                size,
                header,
                entries,
            },
            file,
        })
    }

    /// Entry `e`'s stored bytes, XXH3-checked.
    pub fn read(&self, e: &Entry) -> io::Result<Vec<u8>> {
        stored(&self.file, &self.info.path, e.offset, e.len, e.xxh3)
    }
}

fn stored(f: &File, path: &Path, offset: u64, len: u64, check: u64) -> io::Result<Vec<u8>> {
    let mut b = vec![0u8; usize::try_from(len).map_err(|_| bad(path, "entry past memory"))?];
    read_at(f, &mut b, offset)?;
    if xxh3(&b) != check {
        return Err(bad(path, format!("entry at {offset}: read check failed")));
    }
    Ok(b)
}

/// One volume opened for reading: its index in memory (read, or rebuilt by scanning when unusable), each content
/// file opened at its first read with its size and generation checked against the index.
#[derive(Debug)]
pub struct Volume {
    /// Its folder.
    pub dir: PathBuf,
    /// Its index.
    pub index: IndexBuf,
    /// Why the index was rebuilt in memory (None when read as is).
    pub rebuilt: Option<String>,
    files: Vec<OnceLock<Option<File>>>,
}

impl Volume {
    /// Opens the volume in `dir`. A volume an installer stopped in before its commit is refused with
    /// [`InstallIncomplete`] (install again); one an installer is writing opens at its old index.
    pub fn open(dir: &Path) -> io::Result<Volume> {
        if let InstallState::Incomplete(note) = install_state(dir)? {
            return Err(InstallIncomplete {
                dir: dir.to_path_buf(),
                note,
            }
            .into_io());
        }
        let read = std::fs::read(dir.join(INDEX_NAME))
            .inspect(|b| crate::io::stats::whole(b.len()))
            .map_err(|e| e.to_string())
            .and_then(|b| IndexBuf::parse(b).map_err(|e| e.to_string()));
        let (index, rebuilt) = match read {
            Ok(i) => (i, None),
            Err(why) => {
                let (files, entries) = scan(dir)?;
                let b = index_bytes(&files, &entries, 0).map_err(|e| bad(dir, e))?;
                (IndexBuf::parse(b).map_err(|e| bad(dir, e))?, Some(why))
            }
        };
        let files = (0..index.files().len()).map(|_| OnceLock::new()).collect();
        Ok(Volume {
            dir: dir.to_path_buf(),
            index,
            rebuilt,
            files,
        })
    }

    /// The row of `key`.
    pub fn find(&self, key: &Key) -> Option<Row> {
        self.index.find(key)
    }

    fn file(&self, r: &Row) -> io::Result<&File> {
        let rec = &self.index.files()[r.file as usize];
        let path = self.dir.join(&rec.path);
        self.files[r.file as usize]
            .get_or_init(|| {
                crate::io::stats::open();
                let f = File::open(&path).ok()?;
                let mut h = vec![0u8; FILE_HEADER];
                let size = f.metadata().ok()?.len();
                read_at(&f, &mut h, 0).ok()?;
                let head = parse_file_header(&h, size).ok()?;
                (size == rec.size && head.generation == rec.generation).then_some(f)
            })
            .as_ref()
            .ok_or_else(|| bad(&path, "missing, or not the file the index names (size or generation)"))
    }

    /// `key`'s stored bytes, XXH3-checked (None: no such key).
    pub fn read(&self, key: &Key) -> Option<io::Result<Read>> {
        let r = self.find(key)?;
        Some(self.read_row(&r))
    }

    /// Row `r`'s stored bytes, XXH3-checked.
    pub fn read_row(&self, r: &Row) -> io::Result<Read> {
        let f = self.file(r)?;
        let path = self.dir.join(&self.index.files()[r.file as usize].path);
        let bytes = stored(f, &path, r.offset, r.len, r.xxh3)?;
        Ok(Read {
            entry: self.index.entry(r),
            bytes,
        })
    }

    /// `key`'s unpacked bytes (None: no such key).
    pub fn unpacked(&self, key: &Key) -> Option<io::Result<Vec<u8>>> {
        let r = self.read(key)?;
        Some(r.and_then(|r| unpack(&r.bytes).map_err(|e| bad(&self.dir, e))))
    }

    /// `key`'s record as `T` (None: no such key): the entry's kind must be `T`'s and its kind version one this build
    /// reads ([`Record::decode_version`]); then read-checked, unpacked and decoded.
    pub fn read_record<T: Record>(&self, key: &Key) -> Option<Result<T, RecordError>> {
        let r = self.find(key)?;
        Some(self.read_record_row(&r))
    }

    /// Row `r`'s record as `T`, checked as [`Volume::read_record`].
    pub fn read_record_row<T: Record>(&self, r: &Row) -> Result<T, RecordError> {
        if r.kind != T::KIND.tag() {
            return Err(RecordError::WrongKind {
                key: self.index.entry(r).key,
                want: T::KIND,
            });
        }
        let rd = self.read_row(r)?;
        let u = unpack(&rd.bytes).map_err(|e| bad(&self.dir, format!("{} sub {}: {e}", rd.entry.key.id, r.sub)))?;
        T::decode_version(r.kind_version, &u)
    }

    /// Every record entry read as its kind's type through [`Volume::read_record_row`] (source entries and kinds this
    /// build does not know are skipped): how many of each kind were read, and every failure.
    pub fn verify_records(&self) -> (BTreeMap<Kind, usize>, Vec<(Key, RecordError)>) {
        fn one<T: Record>(v: &Volume, r: &Row) -> Result<(), RecordError> {
            v.read_record_row::<T>(r).map(drop)
        }
        let mut counts = BTreeMap::new();
        let mut errors = Vec::new();
        for i in 0..self.index.len() {
            let r = self.index.row(i);
            let Some(kind) = Kind::from_tag(r.kind) else { continue };
            let got = match kind {
                Kind::Car => one::<car::Car>(self, &r),
                Kind::Course => one::<course::Course>(self, &r),
                Kind::Cell => one::<course::Cell>(self, &r),
                Kind::Physics => one::<course::Physics>(self, &r),
                Kind::RaceLines => one::<race_lines::RaceLines>(self, &r),
                Kind::TexSet => one::<texture::TexSet>(self, &r),
                Kind::Origin => one::<origin::Origin>(self, &r),
                Kind::Codes => one::<codes::Codes>(self, &r),
                Kind::Catalog => one::<catalog::Catalog>(self, &r),
                Kind::Edits => one::<meta::Edits>(self, &r),
                Kind::FieldDefs => one::<meta::FieldDefs>(self, &r),
                Kind::PartKinds => one::<meta::PartKinds>(self, &r),
                Kind::Makers => one::<meta::Makers>(self, &r),
                Kind::Event => one::<event::Event>(self, &r),
                Kind::License => one::<event::License>(self, &r),
                Kind::Award => one::<event::Award>(self, &r),
                Kind::Ui2d => one::<ui2d::Ui2d>(self, &r),
                Kind::EngineSound => one::<engine_sound::EngineSound>(self, &r),
                Kind::UsedLots => one::<used_lots::UsedLots>(self, &r),
                Kind::Gt2Classic => one::<gt2_classic::Gt2Classic>(self, &r),
                Kind::Insert => one::<insert::Insert>(self, &r),
                Kind::League => one::<league::League>(self, &r),
                Kind::EventPlan => one::<league::EventPlan>(self, &r),
                Kind::EventWords => one::<league::EventWords>(self, &r),
                Kind::Source => continue,
            };
            *counts.entry(kind).or_insert(0) += 1;
            if let Err(e) = got {
                errors.push((self.index.entry(&r).key, e));
            }
        }
        (counts, errors)
    }

    /// Unpacked bytes `want` of `key`, reading only the chunks they touch (no XXH3 check: only part is read).
    pub fn unpacked_range(&self, key: &Key, want: Range<usize>) -> Option<io::Result<Vec<u8>>> {
        let r = self.find(key)?;
        let f = match self.file(&r) {
            Ok(f) => f,
            Err(e) => return Some(Err(e)),
        };
        let total = match usize::try_from(r.len) {
            Ok(t) => t,
            Err(_) => return Some(Err(bad(&self.dir, "entry past memory"))),
        };
        let mut rd = |o: u64, l: usize| {
            let mut b = vec![0u8; l];
            read_at(f, &mut b, r.offset + o).map(|_| b)
        };
        Some(unpack_range(&mut rd, total, want).map_err(|e| bad(&self.dir, e)))
    }

    /// Checks everything: each file's SHA-256, each entry's XXH3, unpacking and its SHA-256.
    pub fn verify(&self) -> io::Result<()> {
        for rec in self.index.files() {
            let p = self.dir.join(&rec.path);
            let b = std::fs::read(&p)?;
            if sha256(&b) != rec.sha256 || b.len() as u64 != rec.size {
                return Err(bad(&p, "file hash or size differs from the index"));
            }
        }
        for i in 0..self.index.len() {
            let r = self.index.row(i);
            let got = self.read_row(&r)?;
            let u = unpack(&got.bytes).map_err(|e| bad(&self.dir, format!("{:?}: {e}", got.entry.key)))?;
            if sha256(&u) != r.sha_unpacked || u.len() as u64 != r.unpacked {
                return Err(bad(&self.dir, format!("{:?}: unpacked bytes differ", got.entry.key)));
            }
        }
        Ok(())
    }
}

/// A whole v2 OVol: every volume present under its folder. A key lives in one volume.
#[derive(Debug)]
pub struct Ovol {
    /// Its folder.
    pub root: PathBuf,
    /// The volumes present, in [`VolumeName::ALL`] order.
    pub volumes: Vec<(VolumeName, Volume)>,
    /// The volumes left out as install incomplete (an installer stopped before its commit): the game shows them
    /// as "install incomplete, install again".
    pub incomplete: Vec<InstallIncomplete>,
}

impl Ovol {
    /// Opens every volume present under `root` (a volume folder with neither an index nor content files opens as an
    /// empty volume); an install-incomplete volume is left out and listed in [`Ovol::incomplete`].
    pub fn open(root: &Path) -> io::Result<Ovol> {
        let mut volumes = Vec::new();
        let mut incomplete = Vec::new();
        for name in VolumeName::ALL {
            let dir = root.join(name.dir());
            if dir.is_dir() {
                match Volume::open(&dir) {
                    Ok(v) => volumes.push((name, v)),
                    Err(e) => match InstallIncomplete::of(&e) {
                        Some(i) => incomplete.push(i.clone()),
                        None => return Err(e),
                    },
                }
            }
        }
        Ok(Ovol {
            root: root.to_path_buf(),
            volumes,
            incomplete,
        })
    }

    /// The OVol under `root`, opened once and shared: later calls return the same opened volumes (each index read
    /// once, each content file opened once) until a volume's index changes on disk (an install committed: its size
    /// or modified time differs) or a volume folder comes or goes, when it is opened again. A failed open is not
    /// kept. One stat per volume a call; the game calls this at load points, not per read.
    pub fn shared(root: &Path) -> io::Result<Arc<Ovol>> {
        type Shared = Mutex<BTreeMap<PathBuf, (String, Arc<Ovol>)>>;
        static OPENED: OnceLock<Shared> = OnceLock::new();
        let stamp = Ovol::stamp(root);
        let map = OPENED.get_or_init(Default::default);
        if let Ok(m) = map.lock()
            && let Some((st, o)) = m.get(root)
            && *st == stamp
        {
            return Ok(o.clone());
        }
        let o = Arc::new(Ovol::open(root)?);
        if let Ok(mut m) = map.lock() {
            m.insert(root.to_path_buf(), (stamp, o.clone()));
        }
        Ok(o)
    }

    /// What the OVol under `root` is now, as text: each volume folder's index size and modified time (or that it
    /// is absent). It changes when an install commits (the index is written last) or a volume comes or goes: for
    /// [`Ovol::shared`] and for caches made from the content (the menu's tile pictures). One stat per volume.
    pub fn stamp(root: &Path) -> String {
        let mut out = String::new();
        for n in VolumeName::ALL {
            let dir = root.join(n.dir());
            let one = match std::fs::metadata(dir.join(INDEX_NAME)) {
                Ok(m) => {
                    let t = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos());
                    format!("{}:{}:{t}", n.dir(), m.len())
                }
                Err(_) if dir.is_dir() => format!("{}:no index", n.dir()),
                Err(_) => continue,
            };
            out.push_str(&one);
            out.push(';');
        }
        out
    }

    /// The volume holding `key`.
    pub fn which(&self, key: &Key) -> Option<(VolumeName, &Volume)> {
        self.volumes
            .iter()
            .find(|(_, v)| v.find(key).is_some())
            .map(|(n, v)| (*n, v))
    }

    /// `key`'s unpacked bytes.
    pub fn unpacked(&self, key: &Key) -> Option<io::Result<Vec<u8>>> {
        self.which(key)?.1.unpacked(key)
    }

    /// `key`'s record as `T` from the one volume holding it, checked as [`Volume::read_record`] (None: no volume
    /// holds it). A key in more than one volume is [`RecordError::PerVolume`], never the first copy: the catalog
    /// always (each content volume has its own under the same key), any other key only by a broken install. Read those
    /// with [`Ovol::read_each`].
    pub fn read_record<T: Record>(&self, key: &Key) -> Option<Result<T, RecordError>> {
        let mut holding = self.volumes.iter().filter(|(_, v)| v.find(key).is_some());
        let (_, v) = holding.next()?;
        if T::KIND == Kind::Catalog || holding.next().is_some() {
            return Some(Err(RecordError::PerVolume { key: key.clone() }));
        }
        v.read_record(key)
    }

    /// `key`'s record as `T` from every volume holding it, in lookup order (empty: none holds it).
    pub fn read_each<T: Record>(&self, key: &Key) -> Vec<(VolumeName, Result<T, RecordError>)> {
        self.volumes
            .iter()
            .filter_map(|(n, v)| Some((*n, v.read_record(key)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests;
