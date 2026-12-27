#!/usr/bin/env python3
"""Chooses where the functions of a ROM go, before the linker does.

    place.py <in.o> <out.o> [module...]

The Z80 sees one bank of the ROM in page 2 at a time. The code that seldom runs, that of the `module`s
of hirahira_msx, or of a function of theirs, `module.Type.function`, goes to the far bank: `far_call` (start.s) puts it in page 2 instead of the other
code. While it is there it may call only what is always in sight, in page 1: so all that it reaches,
the interrupt's routines and their constants go first in the object, and the rest of the code after. What
only the far code reaches goes with it.

An object has a section for each function: elf2rel puts them in _CODE in their order, and those with
a name in .data in _DATA, which the Makefile links in the far bank. It prints the bytes of each part,
and exits with 1 if the other code reaches the far one without `far_call`, or what must be in page 1 is
too much for it.
"""

import struct
import sys

SECTION, SYMBOL, RELA = "<10I", "<IIIBBH", "<IIi"
PROGBITS, SYMTAB, RELOCATIONS = 1, 2, 4
WRITE, ALLOC, EXEC = 1, 2, 4
# Page 1 has 16 KB; before the object there are the assembler and the arithmetic, under 2 KB.
IN_SIGHT = 14 * 1024


def main():
    source, target, *modules = sys.argv[1:]
    data = bytearray(open(source, "rb").read())
    table = struct.unpack_from("<I", data, 32)[0]
    size, count, names_at = struct.unpack_from("<HHH", data, 46)
    sections = [list(struct.unpack_from(SECTION, data, table + at * size)) for at in range(count)]

    def text(strings, at):
        start = sections[strings][4] + at
        return data[start : data.index(0, start)].decode()

    names = [text(names_at, section[0]) for section in sections]
    symtab = next(section for section in sections if section[1] == SYMTAB)
    symbols = [
        list(struct.unpack_from(SYMBOL, data, symtab[4] + at)) for at in range(0, symtab[5], 16)
    ]

    # What each section reaches: other sections, and the names that are in none.
    reaches = {at: set() for at in range(count)}
    outside = {at: set() for at in range(count)}
    for section in sections:
        if section[1] != RELOCATIONS:
            continue
        for at in range(section[4], section[4] + section[5], 12):
            symbol = symbols[struct.unpack_from(RELA, data, at)[1] >> 8]
            if symbol[5]:
                reaches[section[7]].add(symbol[5])
            else:
                outside[section[7]].add(text(symtab[6], symbol[0]))

    placed = [at for at in range(count) if sections[at][1] == PROGBITS and sections[at][2] & ALLOC]

    def of(module, at):
        module, *function = module.split(".")
        return (
            f"12hirahira_msx{len(module)}{module}" in names[at]
            and names[at].endswith("".join(f"{len(part)}{part}" for part in function))
            and sections[at][2] & EXEC
        )

    far = {at for at in placed for module in modules if of(module, at)}
    # What only the far code reaches goes with it; the interrupt's routines come from outside.
    reached_by = {at: {by for by in placed if at in reaches[by] and by != at} for at in placed}
    grew = bool(far)
    while grew:
        found = {
            at
            for at in placed
            if at not in far and not sections[at][2] & WRITE and reached_by[at] and reached_by[at] <= far
        }
        grew = bool(found)
        far |= found
    near = set()
    waiting = [at for at in placed if of("vdp", at)] if far else []
    waiting += [other for at in far for other in reaches[at]]
    while waiting:
        at = waiting.pop()
        if at in placed and at not in far and at not in near:
            near.add(at)
            waiting += reaches[at]

    wrong = [
        f"{names[at]} reaches {names[other]}, in the far bank, without far_call"
        for at in placed
        if at not in far and "_far_call" not in outside[at]
        for other in reaches[at] & far
    ]
    total = lambda part: sum(sections[at][5] for at in part)
    if total(near) > IN_SIGHT:
        wrong.append(f"{total(near)} bytes to keep in page 1, over {IN_SIGHT}")
    if wrong:
        sys.exit("\n".join(wrong))

    # The far sections take a new name, at the end of a longer table of names.
    strings = sections[names_at]
    table_of_names = data[strings[4] : strings[4] + strings[5]]
    for at in far:
        sections[at][0] = len(table_of_names)
        sections[at][2] = WRITE | ALLOC
        table_of_names += f".data.{at}\0".encode()
    strings[4], strings[5] = len(data), len(table_of_names)
    data += table_of_names

    # The near sections first; what is not code keeps its place, and everyone its number's meaning.
    rest = [at for at in range(1, count) if at not in near]
    order = [0, *sorted(near), *rest]
    new = {old: at for at, old in enumerate(order)}
    for at, symbol in enumerate(symbols):
        if symbol[5] < 0xFF00:
            symbol[5] = new[symbol[5]]
        struct.pack_into(SYMBOL, data, symtab[4] + at * 16, *symbol)
    for section in sections:
        section[6] = new.get(section[6], section[6])
        if section[1] == RELOCATIONS:
            section[7] = new[section[7]]
    data += bytes(-len(data) % 4)
    struct.pack_into("<I", data, 32, len(data))
    struct.pack_into("<H", data, 50, new[names_at])
    for old in order:
        data += struct.pack(SECTION, *sections[old])
    open(target, "wb").write(data)

    print(f"always in sight {total(near)} bytes, far {total(far)}, the rest {total(set(placed) - near - far)}")


main()
