"""Maintainer build only. Build a dedicated launch reader and a pinned .gtmod.

The archive contains original extensions, replacement bytes and target hashes.
No stock bytes, executable, images, saves or runtime installer UI are copied.
"""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zipfile
import Championship


def sha(data):
    return hashlib.sha256(data).hexdigest()


def startup(root, tmp, csc, allowed):
    src = root / "compatibility/reader"
    files = {n: (src / n).read_text(encoding="utf8") for n in ("Install.cs", "Image.cs", "Json.cs", "Pack.cs")}
    for name, text in files.items():
        (tmp / name).write_bytes(text.encode())
    (tmp / 'allowed').write_bytes(allowed)
    subprocess.run([csc, '/nologo', '/target:winexe', '/platform:x64', '/optimize+',
                    '/deterministic+', '/resource:allowed,allowed', '/out:Reader.exe',
                    *sorted(files)], cwd=tmp, check=True)
    return (tmp / 'Reader.exe').read_bytes()


def main():
    root, ml, csc, exe, output = map(Path, sys.argv[1:])
    sys.path.insert(0, str(root / "compatibility"))
    from bridge import assemble
    from events_native import ORIGINAL, event_image
    from compounds import GRADES
    stock = exe.read_bytes()
    if not __debug__ or sha(stock) != ORIGINAL:
        raise ValueError('Use the verified, unmodified Windows release and enable assertions')
    # Serial allowlist and RM identities from the pinned numerical inputs.
    bench = root / 'benchmarks'
    ref = json.loads((bench / 'signatures.json').read_bytes())
    paint = {a: bytes(c).hex() for a, _, c in ref['paint']}
    allowed = set(json.loads((bench / 'index.ndjson').read_bytes())['serials'].values())
    allowed.update(p for _, p in GRADES.values() if p)
    for g in range(1, 5):
        head, *rows = map(json.loads, (bench / f'gt{g}.ndjson').read_bytes().splitlines())
        for _, k in head['fixed']:
            allowed.update(k['parts'])
        for _, car, body, setup, *_ in rows:
            if body:
                ident = ' '.join(map(str, [car, body, *setup, paint.get(car, '-')]))
                allowed.add(sha(ident.encode('ascii')))
    with tempfile.TemporaryDirectory() as d:
        reader = startup(root, Path(d), csc, '\n'.join(sorted(allowed)).encode('ascii'))
    names = 'multi tyrerouter tyrepanel paint road compact installed'.split()
    writes, code = event_image(None, {n: assemble(ml, n, 0, {}) for n in names}, installed=True)
    code = Championship.extend(writes, code)
    # Mirror Image.cs section layout once at build time. Only the new bytes
    # and guarded replacement records go in the manager-owned archive.
    data = struct.pack('<I', len(reader)) + reader
    new = bytearray(stock)
    plan = []
    def write(i, raw):
        plan.append([i, bytes(raw).hex()])
        new[i:i+len(raw)] = raw
    for i, old, replacement in writes:
        assert stock[i:i+len(old)] == old and len(old)==len(replacement)
        write(i, replacement)
    start = 0x3683000
    address = start + 0x140000
    assert not any(stock[752:872])
    write(134, struct.pack('<H', 12))
    write(208, struct.pack('<I', address + ((len(data)+4095)&~4095)))
    sections = [(b'.rival', 0x3673000, start-0x3673000, 0x60000020, code),
                (b'.events', start, address-start, 0xc0000040, bytes(4)),
                (b'.reader', address, len(data), 0x40000040, data)]
    for i,(name, rva, size, flags, payload) in enumerate(sections):
        length = (len(payload)+511)&~511
        write(752+i*40, struct.pack('<8sIIII12xI', name, size, rva, length, len(new), flags))
        new.extend(payload.ljust(length, b'\0'))
    meta = dict(format='gt99-manager/compatibility-1', id='gt99.manager.events', version='1.1.0',
                target='windows-0.9.3', requires='gt2', capability='career.events/playback-2',
                original=ORIGINAL, result=sha(new), reader=sha(reader), writes=plan)
    with zipfile.ZipFile(output, 'w') as archive:
        for name, payload in [('manifest.json', json.dumps(meta, indent=2).encode()),
                              ('hooks.bin', new[len(stock):])]:
            archive.writestr(zipfile.ZipInfo(name), payload)
    print('Archive', sha(output.read_bytes()), 'Reader', sha(reader), 'Patched', sha(new))


if __name__ == '__main__':
    main()
