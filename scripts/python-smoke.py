#!/usr/bin/env python3
"""Smoke test for the cabriolet-py extension. Run with the built
module importable (the workflow copies the cdylib next to this script
as cabriolet_py.<EXT>):

    python3 scripts/python-smoke.py fixtures/simple_none.cab
"""

import pathlib
import shutil
import sys

ext = pathlib.Path(__file__).parent
built = [p for p in pathlib.Path(__file__).parent.parent.glob("target/debug/libcabriolet_py.*")
         if p.suffix in (".dylib", ".so")]
if built and not list(ext.glob("cabriolet_py.so")):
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
print(f"python smoke: {len(files)} files listed, extract ok, search/detect/append ok")
