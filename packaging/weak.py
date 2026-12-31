"""Takes away versions of glibc that only weak symbols ask for, so that the program starts on a system without them.

GNU ld asks for GLIBC_2.39 because the library of Rust would like `pidfd_spawnp`; Rust looks whether it is there and does without.
The demand gets the name of the oldest version: a symbol that is not found there is empty, as a weak one may be.
Usage: weak.py <program>...
"""
import struct
import sys

NEEDED, VERSYM, DYNSYM = 0x6FFFFFFE, 0x6FFFFFFF, 11


def mend(path):
    data = bytearray(open(path, "rb").read())
    assert data[:6] == b"\x7fELF\x02\x01", f"{path}: not a 64-bit ELF"
    start, size, count = struct.unpack_from("<Q", data, 40)[0], *struct.unpack_from("<HH", data, 58)
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, start + number * size) for number in range(count)]
    by_type = {section[1]: section for section in sections}
    symbols, versions, needed = by_type[DYNSYM], by_type[VERSYM], by_type[NEEDED]
    strong = set()
    for number in range(symbols[5] // 24):
        info, section = struct.unpack_from("<xxxxBxH", data, symbols[4] + number * 24)
        if section == 0 and info >> 4 != 2:
            strong.add(struct.unpack_from("<H", data, versions[4] + number * 2)[0] & 0x7FFF)
    names = sections[needed[6]][4]
    text = lambda at: data[names + at : data.index(0, names + at)].decode()
    age = lambda version: [int(part) for part in version.removeprefix("GLIBC_").split(".")]
    library, demands = needed[4], []
    while True:
        first, following = struct.unpack_from("<II", data, library + 8)
        entry = library + first
        while True:
            key, _, number, name, after = struct.unpack_from("<IHHII", data, entry)
            if text(name).startswith("GLIBC_2."):
                demands.append((age(text(name)), entry, key, number & 0x7FFF in strong, name))
            if not after:
                break
            entry += after
        if not following:
            break
        library += following
    newest = max(demand[0] for demand in demands if demand[3])
    _, _, key, _, name = min(demands)
    for version, entry, _, is_strong, _ in demands:
        if not is_strong and version > newest:
            struct.pack_into("<I", data, entry, key)
            struct.pack_into("<I", data, entry + 8, name)
            print(f"{path}: does without glibc {'.'.join(map(str, version))}")
    open(path, "r+b").write(data)


for program in sys.argv[1:]:
    mend(program)
