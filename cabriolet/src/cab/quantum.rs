//! Quantum decoder, ported 1:1 from the Ruby cabriolet
//! `Decompressors::Quantum` + `QuantumShared` (libmspack `qtmd.c`
//! lineage): adaptive arithmetic coding with 9 models over a 16-bit
//! h/l/c register range.
//!
//! Wire format: 16-bit little-endian words, bits consumed MSB-first
//! within each word; frames are 32 KiB, byte-aligned at frame end with
//! a 0xFF trailer marker.

use crate::error::{Error, Result};

const FRAME_SIZE: usize = 32_768;

/// Position slot base offsets (libmspack qtmd.c).
const POSITION_BASE: [usize; 42] = [
    0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536,
    2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768, 49152, 65536, 98304, 131072, 196608,
    262144, 393216, 524288, 786432, 1048576, 1572864,
];

const EXTRA_BITS: [usize; 42] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 14, 14, 15, 15, 16, 16, 17, 17, 18, 18, 19, 19,
];

const LENGTH_BASE: [usize; 27] = [
    0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 18, 22, 26, 30, 38, 46, 54, 62, 78, 94, 110, 126, 158, 190,
    222, 254,
];

const LENGTH_EXTRA: [usize; 27] = [
    0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

/// Model vector indices (libmspack qtmd model roles).
const MODEL_LIT0: usize = 0;
const MODEL_LIT1: usize = 1;
const MODEL_LIT2: usize = 2;
const MODEL_LIT3: usize = 3;
const MODEL_MATCH24: usize = 4;
const MODEL_MATCH36: usize = 5;
const MODEL_MATCHVAR: usize = 6;
const MODEL_MATCHVARLEN: usize = 7;
const MODEL_SELECTOR: usize = 8;

/// One symbol in an adaptive arithmetic model.
#[derive(Debug, Clone, Copy)]
struct ModelSymbol {
    sym: u32,
    cumfreq: u32,
}

/// An adaptive arithmetic model: `entries` symbols plus one sentinel
/// (`syms[entries]`, cumfreq 0); `shiftsleft` frames until full rebuild.
struct Model {
    syms: Vec<ModelSymbol>,
    entries: usize,
    shiftsleft: i32,
}

impl Model {
    fn new(start: usize, len: usize) -> Self {
        let syms = (0..=len)
            .map(|i| ModelSymbol {
                sym: (start + i) as u32,
                cumfreq: (len - i) as u32,
            })
            .collect();
        Self {
            syms,
            entries: len,
            shiftsleft: 4,
        }
    }
}

/// Linear MSB-first bit cursor over 16-bit LE words; pads zeros past the
/// end (the Ruby Quantum `MSBBitstream#read_byte` returns 0 at buffer
/// end, so reads past EOF decode as zero bits — no EOF error exists).
struct MsbBitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> MsbBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn next_bit(&mut self) -> u32 {
        let byte = if self.pos >> 3 < self.data.len() {
            self.data[self.pos >> 3]
        } else {
            0
        };
        let bit = u32::from((byte >> (7 - (self.pos & 7))) & 1);
        self.pos += 1;
        bit
    }

    fn read_bits(&mut self, num_bits: usize) -> u32 {
        let mut value = 0u32;
        for _ in 0..num_bits {
            value = (value << 1) | self.next_bit();
        }
        {
            use std::fmt::Write as _;
            let mut f = String::new();
            let _ = write!(f, "{},{}\n", num_bits, value);
            if let Ok(mut fh) = std::fs::OpenOptions::new()
                .append(true)
                .open("/tmp/qtm_rust_trace.txt")
            {
                use std::io::Write as _;
                let _ = fh.write_all(f.as_bytes());
            }
        }
        value
    }

    fn byte_align(&mut self) {
        self.pos = (self.pos + 7) & !7;
    }
}

/// Quantum decoder for one folder stream.
pub struct QuantumDecoder<'a> {
    br: MsbBitReader<'a>,
    window: Vec<u8>,
    window_posn: usize,
    frame_todo: usize,
    h: u32,
    l: u32,
    c: u32,
    header_read: bool,
    #[allow(dead_code)]
    window_bits: u32,
    window_size: usize,
    models: Vec<Model>,
}

impl<'a> QuantumDecoder<'a> {
    pub fn new(input: &'a [u8], window_bits: u32) -> Result<Self> {
        if !(10..=21).contains(&window_bits) {
            return Err(Error::InvalidField {
                field: "Quantum window_bits",
                value: window_bits,
            });
        }
        let window_size = 1usize << window_bits;
        let i = (window_bits as usize) * 2;

        let models = vec![
            Model::new(0, 64),        // MODEL_LIT0
            Model::new(64, 64),       // MODEL_LIT1
            Model::new(128, 64),      // MODEL_LIT2
            Model::new(192, 64),      // MODEL_LIT3
            Model::new(0, i.min(24)), // MODEL_MATCH24
            Model::new(0, i.min(36)), // MODEL_MATCH36
            Model::new(0, i),         // MODEL_MATCHVAR
            Model::new(0, 27),        // MODEL_MATCHVARLEN
            Model::new(0, 7),         // MODEL_SELECTOR
        ];

        Ok(Self {
            br: MsbBitReader::new(input),
            window: vec![0u8; window_size],
            window_posn: 0,
            frame_todo: FRAME_SIZE,
            h: 0xFFFF,
            l: 0,
            c: 0,
            header_read: false,
            window_bits,
            window_size,
            models,
        })
    }

    /// Decode the whole folder stream (`output_length` bytes).
    pub fn decode_folder(&mut self, output_length: usize) -> Result<Vec<u8>> {
        let mut output = Vec::with_capacity(output_length.min(1 << 30));
        let mut bytes_todo = output_length;

        while bytes_todo > 0 {
            if !self.header_read {
                // Ruby `read_frame_header`: initialize the C register.
                self.h = 0xFFFF;
                self.l = 0;
                self.c = self.br.read_bits(16);
                self.header_read = true;
            }

            let frame_end = self.window_posn
                + bytes_todo
                    .min(self.frame_todo)
                    .min(self.window_size - self.window_posn);

            while self.window_posn < frame_end {
                let selector = decode_model_symbol(
                    &mut self.models[MODEL_SELECTOR],
                    &mut self.br,
                    &mut self.h,
                    &mut self.l,
                    &mut self.c,
                )? as usize;

                if selector < 4 {
                    let lit_model = match selector {
                        0 => MODEL_LIT0,
                        1 => MODEL_LIT1,
                        2 => MODEL_LIT2,
                        _ => MODEL_LIT3,
                    };
                    let sym = decode_model_symbol(
                        &mut self.models[lit_model],
                        &mut self.br,
                        &mut self.h,
                        &mut self.l,
                        &mut self.c,
                    )? as u8;
                    self.window[self.window_posn] = sym;
                    self.window_posn += 1;
                    self.frame_todo -= 1;
                } else {
                    let (match_offset, match_length) = self.decode_match(selector);
                    if self.window_posn + match_length > self.window_size {
                        return Err(Error::InvalidField {
                            field: "Quantum match exceeds window boundary",
                            value: (self.window_posn + match_length) as u32,
                        });
                    }
                    self.frame_todo -= match_length;
                    self.copy_match(match_offset, match_length);
                }
            }

            // Emit the decoded window prefix (wrap flushes at the end).
            let output_amount = self.window_posn.min(bytes_todo);
            output.extend_from_slice(&self.window[..output_amount]);
            bytes_todo -= output_amount;

            if self.frame_todo == 0 {
                // Frame complete: byte-align, skip trailer until 0xFF,
                // re-read the frame header next iteration.
                self.br.byte_align();
                while self.br.read_bits(8) != 0xFF {}
                self.header_read = false;
                self.frame_todo = FRAME_SIZE;
            }

            if self.window_posn == self.window_size {
                self.window_posn = 0;
            }
        }

        Ok(output)
    }

    /// Ruby `decode_match`: selector 4 (3-byte match, model 4),
    /// selector 5 (4-byte match, model 5), selector 6 (variable length:
    /// model 6len for the length, model 6 for the offset).
    fn decode_match(&mut self, selector: usize) -> (usize, usize) {
        match selector {
            MODEL_MATCH24 => {
                let sym = decode_model_symbol(
                    &mut self.models[MODEL_MATCH24],
                    &mut self.br,
                    &mut self.h,
                    &mut self.l,
                    &mut self.c,
                )
                .unwrap_or(0) as usize;
                let extra = if EXTRA_BITS.len() > sym {
                    EXTRA_BITS[sym]
                } else {
                    0
                };
                let extra = if extra > 0 {
                    usize::try_from(self.br.read_bits(extra)).unwrap_or(0)
                } else {
                    0
                };
                (POSITION_BASE[sym] + extra + 1, 3)
            }
            MODEL_MATCH36 => {
                let sym = decode_model_symbol(
                    &mut self.models[MODEL_MATCH36],
                    &mut self.br,
                    &mut self.h,
                    &mut self.l,
                    &mut self.c,
                )
                .unwrap_or(0) as usize;
                let extra = if EXTRA_BITS.len() > sym {
                    EXTRA_BITS[sym]
                } else {
                    0
                };
                let extra = if extra > 0 {
                    usize::try_from(self.br.read_bits(extra)).unwrap_or(0)
                } else {
                    0
                };
                (POSITION_BASE[sym] + extra + 1, 4)
            }
            MODEL_MATCHVAR => {
                // Variable length: first the length symbol (model 6len),
                // then the offset symbol (model 6).
                let len_sym = decode_model_symbol(
                    &mut self.models[MODEL_MATCHVARLEN],
                    &mut self.br,
                    &mut self.h,
                    &mut self.l,
                    &mut self.c,
                )
                .unwrap_or(0) as usize;
                let length_extra = if LENGTH_EXTRA.len() > len_sym {
                    LENGTH_EXTRA[len_sym]
                } else {
                    0
                };
                let length = LENGTH_BASE[len_sym] + length_extra + 5;

                let off_sym = decode_model_symbol(
                    &mut self.models[MODEL_MATCHVAR],
                    &mut self.br,
                    &mut self.h,
                    &mut self.l,
                    &mut self.c,
                )
                .unwrap_or(0) as usize;
                let offset_extra = if EXTRA_BITS.len() > off_sym {
                    EXTRA_BITS[off_sym]
                } else {
                    0
                };
                let offset = POSITION_BASE[off_sym] + offset_extra + 1;
                (offset, length)
            }
            _ => (0, 0),
        }
    }

    fn copy_match(&mut self, offset: usize, length: usize) {
        for _ in 0..length {
            let src = if offset > self.window_posn {
                self.window_size - (offset - self.window_posn)
            } else {
                self.window_posn - offset
            };
            self.window[self.window_posn] = self.window[src];
            self.window_posn += 1;
        }
    }
}

/// Ruby `decode_symbol` (libmspack `GET_SYMBOL`): arithmetic decode with
/// adaptive frequency updates on the given model.
fn decode_model_symbol(
    model: &mut Model,
    br: &mut MsbBitReader,
    h: &mut u32,
    l: &mut u32,
    c: &mut u32,
) -> Result<u32> {
    let range = ((*h - *l) & 0xFFFF) + 1;
    let symf = ((c
        .wrapping_sub(*l)
        .wrapping_add(1)
        .wrapping_mul(model.syms[0].cumfreq)
        .wrapping_sub(1))
        / range)
        & 0xFFFF;
    let symf = symf as u64;

    let mut i = 1usize;
    while i < model.entries {
        if u64::from(model.syms[i].cumfreq) <= symf {
            break;
        }
        i += 1;
    }

    let sym = model.syms[i - 1].sym;

    let range2 = (*h - *l) + 1;
    let symf0 = model.syms[0].cumfreq;
    *h = *l + (model.syms[i - 1].cumfreq * range2) / symf0 - 1;
    *l += (model.syms[i].cumfreq * range2) / symf0;

    let mut j = i.saturating_sub(1);
    while j >= 1 {
        model.syms[j - 1].cumfreq += 8;
        if j == 1 {
            break;
        }
        j -= 1;
    }

    if model.syms[0].cumfreq > 3800 {
        update_model(model);
    }

    normalize_range(br, h, l, c);
    Ok(sym)
}

/// Ruby `normalize_range`: shift until the top bit aligns, resolving the
/// bit-14 underflow via the carry trick.
fn normalize_range(br: &mut MsbBitReader, h: &mut u32, l: &mut u32, c: &mut u32) {
    loop {
        if (*l & 0x8000) != (*h & 0x8000) {
            // Underflow: bit 14 of l set while bit 14 of h clear.
            if *l & 0x4000 == 0 || *h & 0x4000 != 0 {
                break;
            }
            *c ^= 0x4000;
            *l &= 0x3FFF;
            *h |= 0x4000;
        }
        *l = (*l << 1) & 0xFFFF;
        *h = ((*h << 1) | 1) & 0xFFFF;
        let bit = br.next_bit();
        *c = ((*c << 1) | bit) & 0xFFFF;
    }
}

/// Ruby `update_model` (libmspack `qtmd_update_model`).
fn update_model(model: &mut Model) {
    model.shiftsleft -= 1;

    if model.shiftsleft > 0 {
        // Simple shift: halve frequencies, keep ordering.
        for i in (0..model.entries).rev() {
            model.syms[i].cumfreq >>= 1;
            if model.syms[i].cumfreq <= model.syms[i + 1].cumfreq {
                model.syms[i].cumfreq = model.syms[i + 1].cumfreq + 1;
            }
        }
    } else {
        // Full rebuild: recompute frequencies, sort by frequency.
        model.shiftsleft = 50;
        for i in 0..model.entries {
            model.syms[i].cumfreq -= model.syms[i + 1].cumfreq;
            model.syms[i].cumfreq += 1;
            model.syms[i].cumfreq >>= 1;
        }
        for i in 0..model.entries.saturating_sub(1) {
            for j in (i + 1)..model.entries {
                if model.syms[i].cumfreq < model.syms[j].cumfreq {
                    model.syms.swap(i, j);
                }
            }
        }
        for i in (0..model.entries).rev() {
            model.syms[i].cumfreq += model.syms[i + 1].cumfreq;
        }
    }
}
