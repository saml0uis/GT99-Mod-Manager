"""Build-time bridge from the released reader contract to native series rewards."""
import struct


def extend(writes, raw):
    # Only the loose parser lacks a points row. Use its existing u32 Vec
    # decoder and ownership transfer, targeting Rewards.points_by_place
    # immediately after credits_by_place. No standings or payout hooks.
    base = 0x3673000
    code = bytearray(raw)

    def hook(rva, displaced):
        old = bytes.fromhex(displaced)
        target = base + len(code)
        new = b'\xe9' + struct.pack('<i', target - rva - 5)
        writes.append((rva-0xc00, old, new.ljust(len(old), b'\x90')))
        return old

    def branch(op, target):
        code.extend(bytes.fromhex(op))
        code.extend(struct.pack('<i', target - base - len(code) - 4))

    # Dispatch for exactly four characters. R15 holds the row name, R8
    # points to its first argument, RDI counts arguments. Empty rows keep
    # the native error path. No calls, stack or nonvolatile register spills.
    old = hook(0x110e93b, '41 81 3f 72 75 6c 65')  # cmp dword ptr [r15],"rule"
    code.extend(b'\x41\x81\x3f' + b'pnts')  # cmp [r15],"pnts"
    code.extend(bytes.fromhex('75 0d 48 85 ff 74 08 4c 89 c1'))  # jne original; test rdi,rdi; jz original; mov rcx,r8
    branch('e9', 0x110f61b)
    code.extend(old)
    branch('e9', 0x110e942)

    # On successful decode, the only valid row keys here are pays or
    # pnts. Rust retains R15 across the native call. Advance RSI by one
    # Vec only for pnts and run the original drop + assignment unchanged.
    old = hook(0x110f84b, '48 8b 56 78 48 85 d2')
    code.extend(b'\x41\x81\x3f' + b'pnts')
    code.extend(bytes.fromhex('75 04 48 83 c6 18'))
    code.extend(old)
    branch('e9', 0x110f852)

    # Released bridge only borrowed a one-element prerequisite for place 1.
    # Allow a bounded placement here. The reader permits exactly 1 or 16.
    # Native lookup still requires a saved result, never a round payout.
    old = bytes.fromhex('803803 7519 4084f6 7514 4983ff01 750e 488d7808 b801000000')
    assert code.count(old) == 1
    code = code.replace(old, old.replace(bytes.fromhex('4983ff01 750e'),bytes.fromhex('4983ff10 770e')))
    # Book::refusal always says "Win", even for a final-standing gate.
    # Keep the current Event reference on its single-prerequisite arm.
    # Retail pushes 8 registers and reserves 0xc8 bytes, leaving the
    # caller-provided 32 bytes at rsp+110h unused on this entire arm.
    # No game state or shared text is changed. Only this frame uses them.
    old = hook(0x1258ac7, '4c8b7f18 4c897c2460')
    code.extend(bytes.fromhex('4c89842410010000'))  # save r8
    code.extend(old)
    branch('e9', 0x1258ad0)
    prefix = base + len(code)
    code.extend(b'Finish the ')
    hook(0x12592ee, '488d05f308b001')
    branch('488d05', 0x2d59be8)  # original two format slices
    misses = []

    def skip(op):
        code.extend(bytes.fromhex(op))
        misses.append(len(code))
        code.extend(bytes(4))

    # Check custom namespace, then the same native integer rule read
    # by the entry predicate (56-byte Param, text key, Int tag 1).
    code.extend(bytes.fromhex('4c8b842410010000 4983781011'))
    skip('0f86')  # length <= 17
    code.extend(bytes.fromhex('498b5008'))
    for off, token in [(0, b'gtl-even'), (8, b't-custom')]:
        code.extend(bytes.fromhex('48b9') + token + bytes.fromhex('48394a') + bytes([off]))
        skip('0f85')
    code.extend(bytes.fromhex('807a102d'))
    skip('0f85')
    code.extend(bytes.fromhex('498b4868 498b5070'))  # rules pointer, count
    loop = base + len(code)
    code.extend(bytes.fromhex('4885d2'))
    skip('0f84')
    code.extend(bytes.fromhex('4883c138 48ffca 488379d80e'))
    branch('0f85', loop)
    code.extend(bytes.fromhex('4c8b41d0 49b9') + b'requires' + bytes.fromhex('4d3908'))
    branch('0f85', loop)
    code.extend(bytes.fromhex('41817808') + b'_pla')
    branch('0f85', loop)
    code.extend(bytes.fromhex('664181780c') + b'ce')
    branch('0f85', loop)
    code.extend(bytes.fromhex('8079e001'))
    skip('0f85')
    code.extend(bytes.fromhex('488379e810'))
    skip('0f85')
    # Replace just the prefix. Keep the original event name and suffix.
    code.extend(bytes.fromhex('488b4810 488b5018 488d842410010000'))
    branch('4c8d05', prefix)
    code.extend(bytes.fromhex('4c8900 48c740080b000000 48894810 48895018'))
    for pos in misses:
        struct.pack_into('<i', code, pos, len(code) - pos - 4)
    branch('e9', 0x12592f5)
    assert bytes.fromhex('5c78') not in code[len(raw):]
    assert len(code) < 0x10000
    return bytes(code)
