# cabriolet-rs fuzz targets

`cargo-fuzz` (libFuzzer) targets for the cabriolet readers. Each target is a
stand-alone `[workspace]` so it does not build with the normal workspace.

```bash
cargo install cargo-fuzz
cargo fuzz run cab_parse -- -max_total_time=60
cargo fuzz run formats_parse -- -max_total_time=60
```

Crash artifacts land in `fuzz/artifacts/` (gitignored).

## Targets

- `cab_parse`: parses an arbitrary byte slice as a cabinet, walks the
  CFDATA framing (`folder_blocks`), and decodes each folder stream
  (`folder_stream`) when the declared output stays within 1 MiB.
  `Cabinet::search` probes embedded-cabinet scanning; `extract_all_salvage`
  exercises per-file error collection.
- `formats_parse`: every non-CAB reader (CHM, LIT, HLP, KWAJ, SZDD, OAB,
  InstallShield header) must reject malformed input without panicking.

## Bounded-work analysis

- **Header/dir parsing** is O(input bytes): counts read from the header
  (`folders_count`, `files_count`) are bounded by the 36-byte header fields
  (u16, so at most 131k records) and every record read is prefixed by a
  bounds check (`UnexpectedEof`). No loop can advance without consuming at
  least one byte of input.
- **CFDATA framing** (`folder_blocks`) reads `data_blocks` (u16) headers,
  each 8+ bytes wide and bounds-checked; malformed sizes produce
  `UnexpectedEof`, so the work is O(input size).
- **Folder decode output budget**: `folder_stream` derives its expected
  output from file descriptors (`folder_offset + size`, u32 each). The
  `cab_parse` target only calls it when that sum is ≤ 1 MiB, so a crafted
  LZX stream cannot force an unbounded allocation or decode loop. LZX and
  MSZIP decoders themselves only consume input sequentially and return
  `UnexpectedEof`/`InvalidField` on corrupt bitstreams; output is bounded
  by `output_length`.
- **`search`** scans linearly over `data`, always advancing at least 4 bytes
  per `MSCF` candidate (or the parsed `cbCabinet`), so it cannot loop.
- **Other formats**: all parsers validate lengths before slicing or
  allocating from header counts; CHM section decoding bounds its output by
  the ResetTable uncompressed length and its chunk table by the input size.
  A 1 MiB input with an attacker-chosen large uncompressed length is the
  only remaining expansion vector; fuzz runs use `-rss_limit_mb=2048` and
  targets are bounded by libFuzzer's default `-max_len`.
