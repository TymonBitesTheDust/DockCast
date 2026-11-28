"""Write a COFF object (.syso) with the exe's icon and version info, for the Go linker.

usage: make_syso.py --version 1.2.0 small.ico [big.ico ...] out_windows_amd64.syso
"""
import argparse
import struct
import sys

RT_ICON, RT_GROUP_ICON, RT_VERSION = 3, 14, 16
LANG = 0x0409
IMAGE_REL_AMD64_ADDR32NB = 3


def read_ico(path):
    b = open(path, "rb").read()
    _, typ, count = struct.unpack_from("<HHH", b, 0)
    assert typ == 1, "not an .ico file"
    images = []
    for i in range(count):
        w, h, colors, _, planes, bits, size, off = struct.unpack_from("<BBBBHHII", b, 6 + 16 * i)
        images.append(dict(w=w, h=h, colors=colors, planes=planes or 1, bits=bits or 32, data=b[off:off + size]))
    return images


def pad4(b):
    return b + b"\0" * ((4 - len(b) % 4) % 4)


def vblock(key, value=b"", vtype=1, value_len=None, children=()):
    """One VS_VERSIONINFO-style block: header, key, padding, value, padded children."""
    b = struct.pack("<HHH", 0, 0, vtype) + (key + "\0").encode("utf-16-le")
    b = pad4(b) + value
    for c in children:
        b = pad4(b) + c
    vl = len(value) if value_len is None else value_len
    return struct.pack("<HHH", len(b), vl, vtype) + b[6:]


def version_resource(version, strings):
    parts = [int(x) for x in version.split(".")] + [0, 0, 0, 0]
    ms, ls = (parts[0] << 16) | parts[1], (parts[2] << 16) | parts[3]
    fixed = struct.pack("<13I", 0xFEEF04BD, 0x00010000, ms, ls, ms, ls, 0x3F, 0, 0x00040004, 1, 0, 0, 0)
    strs = [vblock(k, (v + "\0").encode("utf-16-le"), 1, len(v) + 1) for k, v in strings.items()]
    table = vblock("040904b0", children=strs)
    sfi = vblock("StringFileInfo", children=[table])
    vfi = vblock("VarFileInfo", children=[vblock("Translation", struct.pack("<HH", 0x0409, 0x04B0), 0, 4)])
    return vblock("VS_VERSION_INFO", fixed, 0, len(fixed), [sfi, vfi])


def build(images, version=None):
    # resources: (type, id, data)
    res = [(RT_ICON, i + 1, img["data"]) for i, img in enumerate(images)]
    grp = struct.pack("<HHH", 0, 1, len(images))
    for i, img in enumerate(images):
        grp += struct.pack("<BBBBHHIH", img["w"], img["h"], img["colors"], 0, img["planes"], img["bits"], len(img["data"]), i + 1)
    res.append((RT_GROUP_ICON, 1, grp))
    if version:
        v4 = ".".join((version.split(".") + ["0", "0", "0"])[:4])
        res.append((RT_VERSION, 1, version_resource(version, {
            "FileDescription": "DockCast \u2013 HDMI capture viewer",
            "FileVersion": v4,
            "InternalName": "DockCast",
            "OriginalFilename": f"DockCast-{version}.exe",
            "ProductName": "DockCast",
            "ProductVersion": version,
        })))

    types = sorted({t for t, _, _ in res})
    by_type = {t: sorted([(i, d) for tt, i, d in res if tt == t]) for t in types}

    def dir_size(n):
        return 16 + 8 * n

    # Layout: root dir, then one id-dir per type, then one lang-dir per resource, then data entries, then data.
    off = dir_size(len(types))
    type_dir_off = {}
    for t in types:
        type_dir_off[t] = off
        off += dir_size(len(by_type[t]))
    lang_dir_off = {}
    for t in types:
        for i, _ in by_type[t]:
            lang_dir_off[(t, i)] = off
            off += dir_size(1)
    entry_off = {}
    for t in types:
        for i, _ in by_type[t]:
            entry_off[(t, i)] = off
            off += 16
    data_off = {}
    for t in types:
        for i, d in by_type[t]:
            off = (off + 7) & ~7
            data_off[(t, i)] = off
            off += len(d)
    total = (off + 7) & ~7

    sec = bytearray(total)
    relocs = []

    def put_dir(at, entries):  # entries: list of (id, target, is_dir)
        struct.pack_into("<IIHHHH", sec, at, 0, 0, 0, 0, 0, len(entries))
        for k, (ident, target, is_dir) in enumerate(entries):
            struct.pack_into("<II", sec, at + 16 + 8 * k, ident, target | (0x80000000 if is_dir else 0))

    put_dir(0, [(t, type_dir_off[t], True) for t in types])
    for t in types:
        put_dir(type_dir_off[t], [(i, lang_dir_off[(t, i)], True) for i, _ in by_type[t]])
        for i, d in by_type[t]:
            put_dir(lang_dir_off[(t, i)], [(LANG, entry_off[(t, i)], False)])
            e = entry_off[(t, i)]
            # OffsetToData is an RVA: store the section offset and let the linker relocate it.
            struct.pack_into("<IIII", sec, e, data_off[(t, i)], len(d), 0, 0)
            relocs.append(e)
            sec[data_off[(t, i)]:data_off[(t, i)] + len(d)] = d

    # COFF file
    hdr_size, sh_size = 20, 40
    raw_ptr = hdr_size + sh_size
    reloc_ptr = raw_ptr + len(sec)
    sym_ptr = reloc_ptr + 10 * len(relocs)
    out = bytearray()
    out += struct.pack("<HHIIIHH", 0x8664, 1, 0, sym_ptr, 1, 0, 0)
    out += struct.pack("<8sIIIIIIHHI", b".rsrc", 0, 0, len(sec), raw_ptr, reloc_ptr, 0, len(relocs), 0, 0x40000040)
    out += sec
    for r in relocs:
        out += struct.pack("<IIH", r, 0, IMAGE_REL_AMD64_ADDR32NB)
    out += struct.pack("<8sIhHBB", b".rsrc", 0, 1, 0, 3, 0)  # static symbol for section 1
    out += struct.pack("<I", 4)  # empty string table
    return bytes(out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", help="e.g. 1.2.0; adds Windows version info")
    ap.add_argument("files", nargs="+", help="icon files, then the output .syso")
    a = ap.parse_args()
    *icos, out = a.files
    imgs = [i for p in icos for i in read_ico(p)]
    data = build(imgs, a.version)
    open(out, "wb").write(data)
    print(f"wrote {out} ({len(data)} bytes, {len(imgs)} icon images, version {a.version or '-'})")
