#!/usr/bin/env python3
"""Smoke test for the INSTALLED `cabriolet` wheel package.

Run with the wheel installed into the current interpreter:

    python scripts/wheel_smoke.py fixtures/simple_none.cab

Unlike scripts/python-smoke.py (which imports the raw cdylib build
artifact), this exercises the distribution's public package surface:
`import cabriolet`, `cabriolet.detect`, `cabriolet.Cabinet`.
"""

import importlib.metadata
import pathlib
import sys

import cabriolet


def main(fixture: str) -> None:
    data = pathlib.Path(fixture).read_bytes()

    assert cabriolet.detect(data) == "cab", "detect did not report cab"

    cab = cabriolet.Cabinet.parse(data)
    files = cab.files()
    folders = cab.folders()
    assert files, "no files listed"
    assert folders, "no folders listed"

    name, size, _folder_index = files[0]
    content = cab.extract_file(0)
    assert content, "extract_file empty"
    assert len(content) == size, "extract_file size mismatch"
    assert cab.extract_by_name(name) == content, "extract_by_name mismatch"

    assert not cabriolet.Cabinet.search(b"MSCF" + bytes(32)), "false signature parsed"
    merged = cab.append(cab)
    assert len(merged.files()) == len(files) * 2, "append lost files"

    version = importlib.metadata.version("cabriolet")
    print(
        f"wheel smoke ok: cabriolet {version}, "
        f"{len(files)} files listed, extract ok ({len(content)} bytes)"
    )


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "fixtures/simple_none.cab")
