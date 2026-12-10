# Quantum decoder — WORKING (fixed 2026-12-10)

Status: FIXED AND WORKING (2026-12-10). The Quantum folder decode produces
Quantum folder (qtm.txt = the self-test sentence + newline (59 bytes), byte-identical
to 7-Zip. Root cause: the Ruby model boost loop runs while j >= 0
(boosting syms[0], the normalization denominator); the Rust port used
j >= 1, skipping it, so every symbol after the first decoded from a
stale frequency table. Do not merge yet — CI pending; also remove the
leftover read trace in read_bits before landing.

## Established facts (verified against Ruby)

- Stream: mixed.cab folder 2, data_start=323, one CFDATA block,
  compressed=48 bytes payload `d6 06 69 0b cb 47 f0 2c ...`,
  uncompressed=59 bytes. 7-Zip reference: qtm.txt = 59 bytes starting
  "If you can read this, the Quantum decompressor is working!\n".
- Ruby reference (quantum.rb, prepend-instrumented) decodes this
  payload correctly via `Quantum` + arithmetic models (models 7 for
  selector, 0-3 literals, 4/5/6 matches).
- wire format: 16-bit LE words, bits consumed MSB-first per word,
  linear across words (no word-alignment resets within a frame).
- arithmetic coder: 16-bit h/l/c registers; c initialized from
  read_bits(16) at frame header; normalize shifts left with underflow
  carry trick (c ^= 0x4000 when bit 14 differs in pattern).

## Current divergence (last observed)

The Rust port decodes garbage from the same payload — the first
symbols already differ from the Ruby trace. Debug method that worked
for MSZIP/LZX: instrument both Ruby (prepend trace on read_bits_msb)
and Rust (log every read_bits(n)→value) and diff the read sequences;
the first divergent read identifies the bug (bit order, table build,
or range-update arithmetic).

## Suspicion ranking

1. `MsbBitReader::read_bits` — Quantum's MSBBitstream reads 16-bit LE
   words into a 32-bit buffer and consumes MSB-first (same as LZX's
   reader). The current linear-bit implementation should be equivalent
   but verify byte-per-byte against Ruby's buffer state.
2. `decode_symbol` model update arithmetic (cumfreq +8 ordering) —
   port checks needed against qtmd.c.
3. `update_model` rebuild sort — selection sort port may diverge.

## Latest findings (2026-12-09/10)

- The free-function refactor is in place (decode_model_symbol, update_model,
  normalize_range as standalone fns over &mut Model/&mut MsbBitReader and
  &mut h/l/c); mixed.cab folder-2 payload decodes 59 bytes but the content
  is garbage after byte 0 (byte 0 = 'I' correct, byte 1 = 0x30 vs 0x66).
- The model boost loop was fixed off-by-one (syms[j] not syms[j-1]) —
  output unchanged, so the divergence is earlier: arithmetic state (h/l/c)
  after the FIRST decode_model_symbol call likely already diverges from
  Ruby. Next step: instrument both implementations to dump h/l/c after
  every decode_model_symbol + normalize_range and compare.
- Verify against qtmd.c GET_SYMBOL: symf = ((c-l+1)*syms[0].cumfreq - 1) /
  range (unsigned, no wrap); the Rust port uses wrapping ops that may mask
  a real mismatch.
- Note the mixed.cab Quantum folder payload head is d6 06 69 0b cb 47 —
  not "CK"-prefixed (that's MSZIP-only).

## Next steps

1. Instrument Ruby (read_bits trace) and Rust (read trace) on the
   mixed.cab Quantum payload; diff reads.
2. Fix the divergent piece; differential test then goes green.
3. Wire into parser folder_stream (Quantum branch) like LZX.
