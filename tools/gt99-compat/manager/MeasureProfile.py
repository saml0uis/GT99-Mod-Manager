"""Developer-only export of the GT99LAB native evaluator's writes.

Uses the verified retail image only as an input guard. Emits our extension
and replacement bytes only. Never emits original executable regions.
"""
from pathlib import Path
import hashlib
import json
import sys

def main():
    root, assembler, game, output = map(Path, sys.argv[1:])
    sys.path.insert(0, str(root / "compatibility"))
    from bridge import assemble
    from pins import IMAGES, MODULE_HASH
    from events_native import ORIGINAL, event_image
    def sha(data):
        return hashlib.sha256(data).hexdigest()
    if not __debug__:
        raise ValueError("Enable build assertions.")
    raw = game.read_bytes()
    if sha(raw) != ORIGINAL:
        raise ValueError("Expected original 0.9.3.")
    adapters = {n: assemble(assembler, n, 0, {}) for n in
        ("multi", "tyrepanel", "tyrerouter", "panel", "router", "compact", "worker", "road", "paint")}
    if sha(json.dumps(adapters, sort_keys=True).encode()) != MODULE_HASH:
        raise ValueError("Adapter source mismatch.")
    image = event_image(raw, adapters, worker=True)
    if [sha(image), len(image)] != IMAGES["worker"]:
        raise ValueError("Unexpected evaluator.")
    writes = []
    first = None
    for i, (x, y) in enumerate(zip(raw, image)):
        if x != y and first is None:
            first = i
        if x == y and first is not None:
            writes.append((first, image[first:i].hex()))
            first = None
    assert first is None and sum(len(h) for _,h in writes) < 8192
    # Zero padding is implicit in the newly added section.
    import re
    writes.extend((len(raw)+m.start(), m.group().hex())
                  for m in re.finditer(rb"[^\0]+", image[len(raw):]))
    blob = json.dumps(writes, separators=(",", ":")).encode()
    print(sha(blob), len(blob))
    output.write_bytes(blob)

if __name__ == "__main__":
    main()
