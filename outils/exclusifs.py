"""Refuse une application qui utilise LDREX, dont la calculatrice ne veut pas.

    python outils/exclusifs.py rustymaths.nwa

Un `fetch_or`, un `swap` ou un `compare_exchange` sur un atomique se compile avec LDREX et
STREX. L'émulateur les accepte, mais ils peuvent faire redémarrer un Cortex-M7, selon la
façon dont le système a réglé sa mémoire. `load` et `store` ne posent pas ce problème.
"""
import struct
import sys

EXECUTABLE = 4


def code_sections(data):
    """Le nom et le contenu de chaque section de code d'un fichier ELF 32 bits."""
    (table,), (size, count, names) = struct.unpack_from("<I", data, 32), struct.unpack_from("<3H", data, 46)
    sections = [struct.unpack_from("<6I", data, table + i * size) for i in range(count)]
    for name, _, flags, _, offset, length in sections:
        if flags & EXECUTABLE:
            start = sections[names][4] + name
            yield data[start : data.index(b"\0", start)].decode(), data[offset : offset + length]


def exclusive_loads(code):
    """Où se trouvent les LDREX, LDREXB et LDREXH : deux mots de 16 bits chacun."""
    words = struct.unpack(f"<{len(code) // 2}H", code[: len(code) // 2 * 2])
    for i, (first, second) in enumerate(zip(words, words[1:])):
        word = first & 0xFFF0 == 0xE850 and second & 0x0F00 == 0x0F00
        part = first & 0xFFF0 == 0xE8D0 and second & 0x0FFF in (0x0F4F, 0x0F5F)
        if word or part:
            yield 2 * i


if __name__ == "__main__":
    with open(sys.argv[1], "rb") as file:
        found = [(name, at) for name, code in code_sections(file.read()) for at in exclusive_loads(code)]
    for name, at in found:
        print(f"LDREX dans {name}, à {at:#x}")
    if found:
        sys.exit("::error::L'application utilise LDREX (fetch_or, swap...) : la calculatrice peut redémarrer")
    print("Aucun LDREX")
