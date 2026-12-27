#!/usr/bin/env python3
"""Checks what the cartridge keeps (ADR 0048), turning the emulated MSX on again and again.

    keep.py <openmsx> <machine> <rom>

It uses a copy of the ROM, so that openMSX's file with its flash is only ours, and spoils that file as a
flash can be: a record cut short, a sector that is full, one that is not quite erased. The record's shape is
that of msx/hirahira-msx/src/cartridge.rs.
"""

import os
import pathlib
import shutil
import struct
import subprocess
import sys

SECTOR, FIRST, PLACES = 65536, 56 * 16384, 128
NAME = "hirahira-keep"


def summed(record):
    one, two = 0x5A, 0
    for byte in record[4:]:
        one = one + byte & 255
        two = two + one & 255
    return bytes((one, two))


def record(turn, pace, score):
    scores = [0] * 60
    scores[30] = score
    body = struct.pack("<I4B2BH60I", turn, 5, pace, 0, 1, 1, 1, 2027, *scores)
    return b"HH" + summed(b"    " + body) + body


def at(sector, place):
    return FIRST + sector * SECTOR + (place >> 5) * 16384 + (place & 31) * 256


def meaning(kept):
    turn, blossoms, pace = struct.unpack_from("<I2B", kept, 4)
    return turn, blossoms, pace, struct.unpack_from("<I", kept, 16 + 120)[0]


def main():
    openmsx, machine, rom = sys.argv[1:]
    build = pathlib.Path("build")
    copy = build / f"{NAME}.rom"
    shutil.copy(rom, copy)
    image = copy.read_bytes()
    homes = [os.environ.get("OPENMSX_HOME"), pathlib.Path.home() / ".openMSX"]
    folders = [pathlib.Path(home) / "persistent" for home in homes if home]
    files = lambda: [file for folder in folders for file in folder.rglob(f"{NAME}*") if file.is_file()]
    for file in files():
        file.unlink()
    wrong = []

    def expect(what, is_, wanted):
        print(f"{'ok  ' if is_ == wanted else 'FAIL'} {what}: {is_}" + ("" if is_ == wanted else f", not {wanted}"))
        if is_ != wanted:
            wrong.append(what)

    def run(score, mapper="ASCII16-X", shot=None):
        environment = {**os.environ, "SDL_AUDIODRIVER": "dummy", "SCORE": str(score)}
        if shot:
            environment["SHOT"] = shot
        (build / "keep.txt").unlink(missing_ok=True)
        command = [openmsx, "-machine", *machine.split(), "-carta", str(copy), "-romtype", mapper]
        subprocess.run([*command, "-script", "tools/keep.tcl"], env=environment, check=True, timeout=600)
        lines = (build / "keep.txt").read_text().split()
        if len(lines) != 3:
            sys.exit(f"the run ended with {lines}")
        return *(meaning(bytes.fromhex(line)) for line in lines[:2]), int(lines[2])

    def flash():
        found = files()
        if len(found) != 1:
            sys.exit(f"openMSX's file with the flash is not one: {found}")
        return found[0]

    def spoil(*pieces):
        data = bytearray(flash().read_bytes())
        data[FIRST : FIRST + 2 * SECTOR] = b"\xff" * (2 * SECTOR)
        for place, content in pieces:
            data[place : place + len(content)] = content
        flash().write_bytes(data)

    # An ASCII16 keeps nothing, and its game plays as always. A turn of 0 is one never saved.
    before, after, busy = run(111, "ASCII16", "keep-no")
    expect("on an ASCII16 nothing is recalled", before, (0, 0, 0, 0))
    expect("and the flash gets no command", (after[0], busy), (0, 0))
    before, *_ = run(111, "ASCII16")
    expect("nor after the MSX has been off", before, (0, 0, 0, 0))
    expect("and openMSX has no file for it", files(), [])

    before, after, busy = run(222, shot="keep-yes")
    expect("on an ASCII16-X, the first time", before, (0, 0, 0, 0))
    expect("a change is saved", after, (1, 4, 3, 222))
    print(f"     in {busy} ms")
    before, after, _ = run(333)
    expect("after the MSX has been off", before, (1, 4, 3, 222))
    expect("and saved again", after, (2, 4, 4, 333))
    data = flash().read_bytes()
    expect("the game's own code and data are as they were", data[:FIRST] == image[:FIRST], True)
    expect("and after the ROM nothing is written", set(data[len(image) :]), {255})
    expect("two records", [data[at(0, place)] for place in range(3)], [72, 72, 255])

    # The power went while the last record was written, and then while a sector was erased.
    spoil((at(0, 0), record(7, 1, 444)), (at(0, 1), record(8, 2, 555)[:90]))
    before, after, _ = run(666)
    expect("a record cut short is not used", before, (7, 5, 1, 444))
    expect("the next goes after it", after, (8, 5, 2, 666))
    expect("in the third place", flash().read_bytes()[at(0, 2) : at(0, 2) + 2], b"HH")
    junk = bytes(range(256)) * 32
    full = [(at(0, place), record(place + 1, 1, place)) for place in range(PLACES)]
    spoil(*full, *((at(1, 32 * bank), junk) for bank in range(4)))
    before, after, busy = run(777)
    expect("a full sector", before, (128, 5, 1, 127))
    expect("goes on in the other", after, (129, 5, 2, 777))
    print(f"     in {busy} ms, with the other sector erased")
    data = flash().read_bytes()
    expect("which was erased first", set(data[at(1, 1) : at(1, 1) + 256]), {255})
    expect("and the full one is still there", data[at(0, 127) : at(0, 127) + 2], b"HH")
    before, *_ = run(0)
    expect("after the MSX has been off again", before, (129, 5, 2, 777))
    spoil((at(0, 5), junk[:256]), (at(1, 9), junk[:256]))
    before, after, _ = run(888)
    expect("with nothing but junk the game starts from nothing", before, (0, 0, 0, 0))
    expect("and saves", after, (1, 4, 3, 888))
    for file in files():
        file.unlink()
    sys.exit(f"{len(wrong)} wrong" if wrong else 0)


main()
