"""Build an allowlisted standalone archive from the application staging directory."""
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
from hashlib import sha256
import sys,json
app,out=map(Path,sys.argv[1:])
manager=Path(__file__).resolve().parent
name="GT99-Mod-Manager-0.3.0-rc.1-win64.zip"
files={n:(app/n).read_bytes() for n in ("README.md","GT99 Mod Manager.exe","support/gt99-compat.exe","support/Events-0.9.3.gtmod","support/measurements.zst")}
assert set(files)=={f.relative_to(app).as_posix() for f in app.rglob('*') if f.is_file()}
for n in ("CC0-1.0.txt","Dependencies.txt","Rust-library.html"):
 files["Notices/"+n]=(manager/"Notices"/n).read_bytes()
files["Manifest.json"]=json.dumps({"version":"0.3.0-rc.1","files":{n:[len(v),sha256(v).hexdigest()] for n,v in sorted(files.items())}},indent=2).encode()
archive=out/name
with ZipFile(archive,'x') as z:
 for n,b in sorted(files.items()):
  z.writestr(ZipInfo("GT99 Mod Manager/"+n),b,compress_type=ZIP_DEFLATED,compresslevel=9)
with ZipFile(archive) as z:
 assert z.testzip() is None and len(z.namelist())==len(files)
 for n,b in files.items():assert z.read("GT99 Mod Manager/"+n)==b
h=sha256(archive.read_bytes()).hexdigest()
archive.with_suffix('.zip.sha256').write_bytes((h+'  '+name+'\n').encode())
print(name,archive.stat().st_size,h)
