"""Reads the files of the Amiga game for the plates of its site (ADR 0053), with the standard library
only: the LZ of the assets, the flowers of the sprites, the pond and the floppies of AmigaDOS.

The formats are described in assets/build/amiga/README.md, and the LZ in
amiga/hirahira-amiga/src/unpack.rs.
"""


def big(data: bytes, at: int, size: int) -> int:
    """The big-endian number of `size` bytes at `at`."""
    if at + size > len(data):
        raise SystemExit(f"the file stops at {len(data)}, before byte {at + size}")
    return int.from_bytes(data[at : at + size], "big")


def unpack(packed: bytes, size: int) -> bytes:
    """The `size` bytes of an LZ stream."""
    out, at, held, distance = bytearray(), 0, None, 0

    def byte() -> int:
        nonlocal at
        at += 1
        return big(packed, at - 1, 1)

    def nibble() -> int:
        nonlocal held
        if held is not None:
            low, held = held, None
            return low
        both = byte()
        held = both & 15
        return both >> 4

    def word() -> int:
        return byte() << 8 | byte()

    def extended(base: int) -> tuple[int, bool]:
        """The number, and whether it came from a word."""
        more = nibble()
        if more < 15:
            return base + more, False
        more = byte()
        return (base + 15 + more, False) if more < 255 else (word(), True)

    while True:
        token = byte()
        kind, literals, length = token >> 5, token >> 3 & 3, (token & 7) + 2
        if literals == 3:
            literals = extended(3)[0]
        out += packed[at : at + literals]
        at += literals
        if token & 7 == 7:
            length, wide = extended(9)
            if wide and length == 0:
                break
            if wide and length == 1:
                continue
        if kind < 2:
            distance = (nibble() << 1 | kind & 1) + 1
        elif kind < 4:
            distance = ((kind & 1) << 8 | byte()) + 1
        elif kind < 6:
            high = nibble()
            distance = (high << 9 | (kind & 1) << 8 | byte()) + 513
        elif kind == 6:
            distance = word() + 1
        if not 0 < distance <= len(out):
            raise SystemExit("the LZ stream copies from before its start")
        for _ in range(length):
            out.append(out[-distance])
    if len(out) != size:
        raise SystemExit(f"the LZ stream has {len(out)} bytes, not {size}")
    return bytes(out)


def rgb(data: bytes, at: int) -> str:
    return "#" + data[at : at + 3].hex()


def planar(data: bytes, width: int, height: int, planes: int, interleaved: bool) -> list[list[int]]:
    """The pixels of a picture in planes: row by row if `interleaved`, or one plane after the other."""
    row = width // 8
    rows = []
    for y in range(height):
        starts = [(y * planes + p) * row if interleaved else (p * height + y) * row for p in range(planes)]
        lines = [big(data, start, row) for start in starts]
        rows.append([sum((line >> (width - 1 - x) & 1) << p for p, line in enumerate(lines)) for x in range(width)])
    return rows


def banks(data: bytes) -> list[dict]:
    """The flowers of `sprites-<season>.hhb`, open: the 15 colours of each, its pixels, 0 to 15, and the
    first and the last drawn in each row."""
    if data[:6] != b"HHBK\0\2":
        raise SystemExit("not the flowers of the sprites")
    side, flowers, frames, words = (big(data, at, 2) for at in (6, 8, 10, 12))
    found, at = [], 14 + 45 * flowers
    for flower in range(flowers):
        for frame in range(frames):
            length = big(data, at, 2)
            if frame == 0:
                raw = unpack(data[at + 2 : at + 2 + length], side * 8 * words + 2 * side)
                spans = raw[side * 8 * words :]
                found.append({
                    "colours": [rgb(data, 14 + 45 * flower + 3 * slot) for slot in range(15)],
                    "pixels": [line[:side] for line in planar(raw, 16 * words, side, 4, True)],
                    "spans": [(spans[2 * y], spans[2 * y + 1]) for y in range(side)],
                })
            at += 2 + length
    if at != len(data):
        raise SystemExit("the flowers of the sprites do not end where they should")
    return found


def sections(data: bytes) -> list[bytes]:
    """The sections of `pond.hhw`."""
    if data[:6] != b"HHPD\0\1":
        raise SystemExit("not the pond")
    entries = [[big(data, 8 + 12 * index + 4 * part, 4) for part in range(3)] for index in range(big(data, 6, 2))]
    return [unpack(data[start : start + packed], size) for start, packed, size in entries]


BLOCK = 512


def volume(disk: bytes) -> dict:
    """What every block of an AmigaDOS floppy holds, FFS, 880 KiB: the name of the volume, and for each
    block the file whose bytes it has with its place among them, or what the filesystem keeps there."""
    if len(disk) != 1760 * BLOCK or disk[:4] != b"DOS\1":
        raise SystemExit("not an FFS floppy of 880 KiB")
    long = lambda block, at: big(disk, block * BLOCK + (at if at >= 0 else BLOCK + at), 4)
    text = lambda block: disk[block * BLOCK + 433 : block * BLOCK + 433 + disk[block * BLOCK + 432]].decode("latin-1")
    root = len(disk) // BLOCK // 2
    if long(root, 0) != 2 or long(root, -4) != 1:
        raise SystemExit("the floppy has no root")
    blocks: list = [None] * (len(disk) // BLOCK)
    blocks[0] = blocks[1] = ("boot", 0)
    blocks[root] = ("system", 0)
    bitmap = long(root, 316)
    blocks[bitmap] = ("system", 0)
    files: dict[str, bytes] = {}

    def visit(folder: int, path: str) -> None:
        for slot in range(72):
            entry = long(folder, 24 + 4 * slot)
            while entry:
                name, kind = path + text(entry), long(entry, -4)
                blocks[entry] = ("system", 0)
                if kind == 2:
                    visit(entry, name + "/")
                elif kind == 0xFFFFFFFD:
                    size, head, data = long(entry, -188), entry, bytearray()
                    while head:
                        blocks[head] = ("system", 0)
                        for index in range(long(head, 8)):
                            block = long(head, 308 - 4 * index)
                            blocks[block] = (name, len(data))
                            data += disk[block * BLOCK : (block + 1) * BLOCK]
                        head = long(head, -8)
                    if len(data) < size:
                        raise SystemExit(f"{name} is not whole")
                    files[name] = bytes(data[:size])
                else:
                    raise SystemExit(f"{name}: an entry of a kind not known, {kind:#x}")
                entry = long(entry, -16)

    visit(root, "")
    # The bitmap has a 1 for each free block, from the third: it must agree.
    for block in range(2, len(blocks)):
        free = long(bitmap, 4 + 4 * ((block - 2) // 32)) >> ((block - 2) % 32) & 1
        if free != (blocks[block] is None):
            raise SystemExit(f"block {block}: the bitmap says otherwise")
    return {"name": text(root), "blocks": blocks, "files": files}
