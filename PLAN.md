# PLAN — cabriolet-rs: full Rust port of cabriolet

The Ruby cabriolet gem is the algorithmic reference. Every module is a
translation of the corresponding Ruby file, gated by differential tests
(Ruby ↔ Rust byte-identical). Multi-language bindings ship over one core:
Ruby via magnus, Python via pyo3, TypeScript via wasm-bindgen.

## Milestones and dependency graph

```
 M0 detect + CAB structures/parser + stored extract   [DONE 2026-12-09]
        │
        ▼
 M1 CAB read: LZSS → MSZIP (miniz) → LZX → Quantum    [week 1–3]  ← differential vs Ruby
        │            └──────────────┬───────────────┐
        ▼                           ▼               ▼
 M2 embedded-CAB search, salvage, split sets,     CHM/ITSF   (week 3–5)
    external CABs, reserve areas                              (HLP week 5–6)
        │
        ▼
 M3 KWAJ/SZDD/OAB → LIT → InstallShield            (week 5–8)
        │
        ▼
 M4 writers/compressors (CAB MSZIP/LZX/Quantum/LZSS,
    KWAJ/SZDD/CHM writers), validator, repairer,
    modifier, streaming                             (week 8–10)
        │
        ▼
 M5 bindings: rb (magnus) → py (pyo3) → wasm       (from week 3 incremental; complete week 10)
        │
        ▼
 M6 release plumbing: crates.io, rubygems native gems, PyPI wheels, npm package (week 10–12)
```

Cross-repo dependencies:

```
 omnizip-rs
   ├─ omnizip-ole full CFB reader        (week 1–2)  ← foundation for MSI
   ├─ omnizip-msi database reader        (week 2–3)  ← needs CAB for embedded cabinets
   └─ Backends routing cab/msi via ffi   (week 4)
 excavate-rs (detect + recursive walker) (week 2–5) ← needs CAB + MSI from above
 Fontist sweep on the Rust path          (week 10–12)
```

## ETAs (focused working days; validation is the long pole)

| Milestone | Days | Gate |
|---|---|---|
| M0 detect + CAB structures + stored extract | 1 (done) | wire-format unit tests |
| M1 CAB read (LZSS, MSZIP, LZX, Quantum) | 12–16 | differential byte-identical vs Ruby on `cabextract` fixtures + Adobe FontPack (218 files) |
| M2 embedded search/salvage/splits + CHM + HLP | 8–10 | differential + Office installer corpus |
| M3 KWAJ/SZDD/OAB + LIT + InstallShield | 12–15 | differential per format |
| M4 writers + validator/repairer/modifier/streaming | 10–14 | Ruby↔Rust round-trip + Ruby-side validation suite |
| M5 bindings (magnus, pyo3, wasm-bindgen) | 8–12 | Ruby gem native smoke, PyPI wheel smoke, npm wasm smoke; `OMNIZIP_BACKEND`-style equivalence |
| Total core parity | ~10–14 weeks calendar with review gates |

## Invariants

- `#![forbid(unsafe_code)]` workspace-wide.
- Bounded work: worst-case analysis for every loop that decodes untrusted
  data (the Ruby-side lesson from omnizip-rs#388/#408 applies).
- Deterministic decode; writers byte-identical across runs and machines.
- No third-party decompressor crates where the algorithm is part of the
  port (LZX, Quantum, MSZIP wrappers are translated from the Ruby code);
  `miniz_oxide` may serve as the raw deflate engine behind MSZIP, matching
  omnizip-deflate's choice.

## References

- omnizip-rs#748 — master parity issue (this repo feeds its M2–M5).
- cabriolet#34 — the LZX end-of-frame alignment bug; the Rust LZX decoder
  must include a regression test for the final-frame word alignment.
- The Adobe FontPack cabinet (`FontPack1902120058_XtdAlf_Lang_DC.msi`) is
  the canonical hard fixture: 14 LZX folders, 218 files, real-world
  Microsoft compressor output.
