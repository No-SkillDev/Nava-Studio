"""Compile Nava.ico and the version in Cargo.toml into Nava.res.

Produces the same resources as Nava.rc without a separate resource compiler.
"""
from pathlib import Path
from re import search
from struct import pack, unpack_from

here = Path(__file__).resolve().parent
LANG = 0x409


def entry(kind, name, flags, data):
    head = pack("<IIHHHHIHHII", len(data), 32, 0xFFFF, kind, 0xFFFF, name, 0, flags, LANG, 0, 0)
    return head + data + bytes(-len(data) % 4)


def block(key, value=b"", text=False, children=()):
    """One node of a VERSIONINFO tree. Text lengths count characters."""
    body = bytes(6) + (key + "\0").encode("utf-16-le")
    body += bytes(-len(body) % 4) + value
    for child in children:
        body += bytes(-len(body) % 4) + child
    size = len(value) // 2 if text else len(value)
    return pack("<HHH", len(body), size, int(text)) + body[6:]


def version_info(version):
    a, b, c = map(int, version.split("-")[0].split("."))
    high, low = a << 16 | b, c << 16
    fixed = pack("<13I", 0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0)
    strings = {
        "FileDescription": "Nava Studio",
        "FileVersion": version,
        "InternalName": "Nava",
        "OriginalFilename": "Nava.exe",
        "ProductName": "Nava Studio",
        "ProductVersion": version,
        "Comments": "Screen recording and live production",
    }
    table = [block(k, (v + "\0").encode("utf-16-le"), True) for k, v in strings.items()]
    return block(
        "VS_VERSION_INFO",
        fixed,
        children=[
            block("StringFileInfo", text=True, children=[block("040904b0", text=True, children=table)]),
            block("VarFileInfo", text=True, children=[block("Translation", pack("<HH", LANG, 1200))]),
        ],
    )


def main():
    version = search(r'^version = "(.+?)"', (here.parent / "Cargo.toml").read_text("utf-8"), 8)[1]
    ico = (here / "Nava.ico").read_bytes()
    count = unpack_from("<H", ico, 4)[0]
    out = pack("<IIHHHHIHHII", 0, 32, 0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0)
    group = ico[:6]
    for i in range(count):
        item = ico[6 + 16 * i : 22 + 16 * i]
        size, at = unpack_from("<II", item, 8)
        out += entry(3, i + 1, 0x1010, ico[at : at + size])
        group += item[:12] + pack("<H", i + 1)
    out += entry(14, 1, 0x1030, group)
    out += entry(16, 1, 0x30, version_info(version))
    (here / "Nava.res").write_bytes(out)
    rc = here / "Nava.rc"
    old = search(r'"FileVersion", "(.+?)"', rc.read_text("utf-8"))[1]
    text = rc.read_text("utf-8").replace(old, version)
    rc.write_text(__import__("re").sub(r"(?m)^(FILEVERSION|PRODUCTVERSION) .*", r"\1 " + version.split("-")[0].replace(".", ",") + ",0", text), "utf-8", newline="\n")


if __name__ == "__main__":
    main()
