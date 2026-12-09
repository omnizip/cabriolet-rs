# cabriolet-rs

Rust port of [cabriolet](https://github.com/omnizip/cabriolet) — Microsoft
compression formats: **CAB** (none / MSZIP / LZX / Quantum / LZSS), **CHM**,
**HLP** (WinHelp + QuickHelp), **LIT**, **KWAJ**, **SZDD**, **OAB**, and
**InstallShield** cabinet sets.

Status, milestones, and the full dependency graph live in [PLAN.md](PLAN.md).
The Ruby gem is the algorithmic reference; the differential harness keeps
Rust output byte-identical.

## Status

| Area | Status |
|---|---|
| Format detection | done |
| CAB structures + parser + stored (none) extraction | done |
| CAB MSZIP / LZX / Quantum / LZSS | porting |
| CHM, HLP, LIT, KWAJ, SZDD, OAB, InstallShield | planned |
| Writers / compressors | planned |
| Ruby (magnus) / Python (pyo3) / WASM (wasm-bindgen) bindings | planned |

## License

MIT OR Apache-2.0.
