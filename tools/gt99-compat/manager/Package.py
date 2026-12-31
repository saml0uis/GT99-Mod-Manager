"""Maintainer-only inventory and deterministic candidate archive. Run via Release.ps1."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import zipfile

NAME = "GT99-Mod-Manager-0.1.0-rc.2-win64"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def check(ok, message):
    if not ok:
        raise RuntimeError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def command(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8").strip()


def notices(dest):
    dest.mkdir()
    shutil.copyfile(ROOT / "LICENSE", dest / "CC0-1.0.txt")
    rust = Path(command("rustc", "--print", "sysroot")) / "share/doc/rust"
    shutil.copyfile(rust / "COPYRIGHT-library.html", dest / "Rust-library.html")
    registry = Path(os.environ["CARGO_HOME"]) / "registry"
    graph = command("cargo", "tree", "-p", "gt99-compat", "--offline", "--locked",
                    "--target", "x86_64-pc-windows-msvc", "-e", "normal,build",
                    "--prefix", "none", "--format", "{p}")
    crates = sorted({tuple(line.split()[:2]) for line in graph.splitlines() if ":\\" not in line})
    index = ["Rust dependencies including build tools. See also Rust-library.html.",
             "Identical license texts are listed once, with every applicable crate.\n"]
    texts = {}
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    for name, version in crates:
        ver = version.removeprefix("v")
        key = name + "-" + ver
        checksum = re.search(r'name = "' + re.escape(name) + r'"\nversion = "' + re.escape(ver)
                             + r'"\nsource = "registry\+[^"]+"\nchecksum = "([a-f0-9]+)"', lock)
        check(checksum, "Unexpected package source " + key)
        folders = list((registry / "src").glob("index.crates.io-*/" + key))
        check(len(folders) == 1, "Use one standard crates.io cache for " + key)
        folder = folders[0]
        original = registry / "cache" / folder.parent.name / (key + ".crate")
        check(digest(original.read_bytes()) == checksum[1], "Crate mismatch " + key)
        metadata = (folder / "Cargo.toml").read_text(encoding="utf-8")
        terms = re.search(r'(?m)^license = "([^"]+)"', metadata)
        check(terms, "Review terms for " + key)
        index.append(f"{key}   {terms[1]}   https://crates.io/crates/{name}/{ver}")
        files = sorted(f for f in folder.iterdir() if f.is_file()
                       and f.name.upper().startswith(("LICEN", "NOTICE", "COPY")))
        check(files, "No notices for " + key)
        if name == "zstd-sys":
            files.append(folder / "zstd/LICENSE")
        for file in files:
            text = file.read_text(encoding="utf-8").strip()
            texts.setdefault(text, []).append(key + "/" + file.relative_to(folder).as_posix())
    for text, sources in texts.items():
        index.extend(["\n" + "=" * 60, *sources, "", text])
    (dest / "Dependencies.txt").write_bytes(("\n".join(index) + "\n").encode())
    return len(crates)


def main(out):
    src = out / "Portable"
    info = src / "Documentation"
    info.mkdir()
    for name in ("Guide.md", "Provenance.md"):
        shutil.copyfile(HERE / name, info / name)
    count = notices(info / "Notices")
    support = src / "support"
    with zipfile.ZipFile(support / "Events-0.9.3.gtmod") as patch:
        check(sorted(patch.namelist()) == ["hooks.bin", "manifest.json"], "Unexpected hook members")
        manifest = json.loads(patch.read("manifest.json"))
        check(manifest["version"] == "1.1.0", "Review hook version")
    check(digest((HERE.parent / "src/yaml/groups.json").read_bytes()) ==
          "49267e9997a6706aa6ad96cf2a0e11abdecc990aa1b19afa0fddab911266bbc6",
          "Review Studio name groups")
    check(digest((HERE.parent / "src/classes.txt").read_bytes()) ==
          "c0577d8237b224174cb504f5f1286c7413274f38fd10983d419f1d219f24d028", "Review class labels")
    roles = {
        "GT99 Mod Manager.exe": "Windows Forms manager and visual YAML editor",
        "README.md": "Getting started and upgrade instructions",
        "support/gt99-compat.exe": "Retail validator, compiler, adapter and measured solver",
        "support/measurements.zst": "Pinned GT99LAB Stage 2 numerical inputs",
        "support/Events-0.9.3.gtmod": "Guarded replacement records, hooks and launch reader",
        "Documentation/Guide.md": "Usage and YAML reference",
        "Documentation/Provenance.md": "Build inputs and distribution status",
        "Documentation/Notices/Dependencies.txt": "Dependency index and notices",
        "Documentation/Notices/CC0-1.0.txt": "CC0 terms for upstream and owned contributions",
        "Documentation/Notices/Rust-library.html": "Standard library copyright notices",
    }
    for f in (HERE / "Samples").rglob("*.yaml"):
        roles[f.relative_to(HERE).as_posix()] = "Example event source"
    check(set(roles) == {x.relative_to(src).as_posix() for x in src.rglob("*") if x.is_file()},
          "Missing or unexpected file in portable output")
    records = []
    for name, role in sorted(roles.items()):
        data = (src / name).read_bytes()
        check(not re.search(rb"(?i)[a-z]:[\\/](?:users|github|gt99)[\\/]", data.replace(b"\0", b"")),
              "Local path in " + name)
        check(0 < len(data) < 16 << 20, "Unexpected size " + name)
        records.append(dict(file=name, size=len(data), sha256=digest(data), purpose=role))
    (info / "Manifest.json").write_bytes((json.dumps(dict(build=NAME, rust_dependencies=count,
         contents_excluding_this_manifest=records), indent=2) + "\n").encode())
    files = sorted(x for x in src.rglob("*") if x.is_file())
    target = out / (NAME + ".zip")
    with zipfile.ZipFile(target, "x") as z:
        for f in files:
            zi = zipfile.ZipInfo(f.relative_to(out).as_posix())
            zi.create_system = 0
            zi.external_attr = 32
            z.writestr(zi, f.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    with zipfile.ZipFile(target) as z:
        check(z.testzip() is None and all(z.read(f.relative_to(out).as_posix()) == f.read_bytes()
              for f in files), "Archive verification failed")
    line = digest(target.read_bytes()) + "  " + target.name
    target.with_suffix(".zip.sha256").write_bytes((line + "\n").encode("ascii"))
    print(len(files), "files,", sum(f.stat().st_size for f in files), "unpacked bytes,",
          target.stat().st_size, "ZIP bytes")
    print(line)


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
