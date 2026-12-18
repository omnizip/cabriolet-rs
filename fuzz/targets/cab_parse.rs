//! Fuzz target: parse a CAB, walk its folders/blocks, and decode folder
//! streams with a bounded output budget.
//!
//! Run with:
//!   cargo fuzz run cab_parse -- -max_total_time=60

#![no_main]

/// Cap on decoded folder output so a crafted LZX stream cannot make the
/// fuzzer allocate or compute unboundedly (decompression-bomb guard).
#[cfg(fuzzing)]
const MAX_DECODED: usize = 1 << 20;

#[cfg(fuzzing)]
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Ok(cab) = cabriolet::Cabinet::parse(data.to_vec()) else {
        return;
    };
    let _ = search_probe(data);
    for folder in 0..cab.folders.len() {
        let _ = cab.folder_blocks(folder);
        let output_length = cab
            .files
            .iter()
            .filter(|f| usize::from(f.folder) == folder)
            .map(|f| f.folder_offset as usize + f.size as usize)
            .max()
            .unwrap_or(0);
        if output_length <= MAX_DECODED {
            let _ = cab.folder_stream(folder);
        }
    }
    let _ = cab.extract_all_salvage();
});

#[cfg(fuzzing)]
fn search_probe(data: &[u8]) -> usize {
    cabriolet::Cabinet::search(data).len()
}

#[cfg(not(fuzzing))]
#[allow(dead_code)]
fn main() {
    eprintln!("This binary is a fuzz target. Build with --cfg fuzzing and cargo-fuzz.");
}
