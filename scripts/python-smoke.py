#!/usr/bin/env python3
"""Smoke test for the cabriolet-py extension. Run with the built
module importable (the workflow copies the cdylib next to this script
as cabriolet_py.<EXT>):

    python3 scripts/python-smoke.py fixtures/simple_none.cab
"""

import pathlib
import shutil
import sys
import tempfile

here = pathlib.Path(__file__).resolve().parent
root = here.parent
ext = here
built = [p for p in root.glob("target/debug/libcabriolet_py.*")
         if p.suffix in (".dylib", ".so")]
if built:
    # Python's import suffix is .so on both Linux and macOS.
    shutil.copy(built[0], ext / "cabriolet_py.so")
sys.path.insert(0, str(ext))
import cabriolet_py  # noqa: E402

data = pathlib.Path(sys.argv[1]).read_bytes()
cab = cabriolet_py.Cabinet.parse(data)
files = cab.files()
assert files, "no files listed"
assert cab.folders(), "no folders listed"
content = cab.extract_file(0)
assert content, "extract_file empty"
assert cab.extract_by_name(files[0][0]) == content, "extract_by_name mismatch"
assert not cabriolet_py.Cabinet.search(b"MSCF" + bytes(32)), "false signature parsed"
assert cabriolet_py.detect(data) == "cab", "detect wrong"
merged = cab.append(cab)
assert len(merged.files()) == len(files) * 2, "append lost files"
print(f"python smoke: cab {len(files)} files listed, extract ok")

bindings = root / "fixtures" / "bindings"

# CHM
chm_data = (bindings / "imlib2.chm").read_bytes()
assert cabriolet_py.detect(chm_data) == "chm", "chm detect"
chm = cabriolet_py.Chm.parse(chm_data)
chm_files = {name.lstrip("/"): size for name, size, _, _ in chm.files()}
assert chm_files.get("index.html") == 38719, "chm list"
assert len(chm.extract("index.html")) == 38719, "chm extract"
assert chm.extract("missing") is None, "chm missing entry"
assert len(chm.extract_all()) == len(chm.files()), "chm extract_all"
print(f"python smoke: chm {len(chm_files)} files listed, extract ok")

# LIT
lit_data = (root / "fixtures" / "lit_lzx.lit").read_bytes()
assert cabriolet_py.detect(lit_data) == "lit", "lit detect"
lit = cabriolet_py.Lit.parse(lit_data)
lit_files = lit.files(True)
assert any(f[0] == "/data/book/text" and f[1] == "text.txt" for f in lit_files), "lit manifest"
assert lit.extract("/data/readme.txt") == b"plain section-0 readme\n", "lit section 0"
assert len(lit.extract("/data/book/text")) == 74000, "lit lzx extract"
sections = lit.sections()
assert any(s[1] == "MSCompressed" and s[3] for s in sections), "lit sections"
lit2 = cabriolet_py.Lit.parse((root / "fixtures" / "lit_ruby_compressor.lit").read_bytes())
assert lit2.extract("sub/b.txt") == b"second LIT file\n", "lit ruby-generated extract"
print(f"python smoke: lit {len(lit_files)} files listed, lzx extract ok")

# HLP
hlp_data = (bindings / "se.hlp").read_bytes()
assert cabriolet_py.detect(hlp_data) == "hlp", "hlp detect"
hlp = cabriolet_py.Hlp.parse(hlp_data)
assert hlp.format_name() == "winhelp4", "hlp format"
assert len(hlp.files()) == 9, "hlp list"
assert hlp.extract("|SYSTEM"), "hlp extract"
assert len(hlp.extract_all()) == 9, "hlp extract_all"
print("python smoke: hlp list/extract ok")

# KWAJ
kwaj_data = (bindings / "f00.kwj").read_bytes()
assert cabriolet_py.detect(kwaj_data) == "kwaj", "kwaj detect"
assert cabriolet_py.kwaj_parse(kwaj_data)[0] == "None", "kwaj header"
assert cabriolet_py.kwaj_extract(kwaj_data) == (bindings / "f00.out").read_bytes(), "kwaj extract"

# SZDD
szdd_data = (bindings / "sample.szdd").read_bytes()
assert cabriolet_py.detect(szdd_data) == "szdd", "szdd detect"
assert cabriolet_py.szdd_parse(szdd_data)[0] == "normal", "szdd header"
assert cabriolet_py.szdd_parse(szdd_data)[2] == ord("t"), "szdd missing char"
assert cabriolet_py.szdd_extract(szdd_data) == (bindings / "sample.out").read_bytes(), "szdd extract"
print("python smoke: kwaj/szdd extract ok")

# OAB
oab_simple = (bindings / "test_simple.oab").read_bytes()
assert cabriolet_py.detect(oab_simple) == "oab", "oab detect"
assert cabriolet_py.oab_decompress_full(oab_simple) == b"Hello, World! This is a test file.\n", "oab full"
oab_large = (bindings / "test_large.oab").read_bytes()
assert len(cabriolet_py.oab_decompress_full(oab_large)) > 0, "oab large"
print("python smoke: oab extract ok")

# InstallShield
is_dir = root / "fixtures" / "installshield" / "v5_basic"
hdr = (is_dir / "data1.hdr").read_bytes()
assert cabriolet_py.detect(hdr) == "install_shield", "installshield detect"
isc = cabriolet_py.InstallShield.open(str(is_dir / "data1.hdr"))
is_files = isc.files()
assert [f["name"] for f in is_files] == [
    "Program Files\\readme.txt",
    "Program Files\\app.bin",
    "Program Files\\empty.bin",
], "installshield list"
assert isc.directories() == ["Program Files"], "installshield directories"
assert isc.test_all() == (3, 0, []), "installshield test_all"
out = tempfile.mkdtemp(prefix="cabriolet-smoke-")
try:
    extracted, failed, failures = isc.extract_all(out)
    assert (extracted, failed, failures) == (3, 0, []), "installshield extract_all"
    assert (pathlib.Path(out) / "Program Files" / "readme.txt").read_bytes() == b"readme"
finally:
    shutil.rmtree(out)
print("python smoke: installshield list/test/extract ok")
print("python smoke: all formats ok")
