//! Fuzz target: every non-CAB format reader must reject malformed input
//! without panicking.
//!
//! Run with:
//!   cargo fuzz run formats_parse -- -max_total_time=60

#![no_main]

#[cfg(fuzzing)]
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(chm) = cabriolet::chm::Chm::parse(data.to_vec()) {
        let _ = chm.extract_all();
    }
    if let Ok(lit) = cabriolet::lit::Lit::parse(data.to_vec()) {
        let _ = lit.list_files(true);
        for section in 0..lit.sections.len() {
            let _ = lit.section_data(section);
        }
    }
    let _ = cabriolet::hlp::Hlp::parse(data.to_vec());
    let _ = cabriolet::kwaj::decompress(data);
    let _ = cabriolet::szdd::decompress(data);
    let _ = cabriolet::oab::decompress_full(data);
    let _ = cabriolet::installshield::parse_header_data(data, None);
});

#[cfg(not(fuzzing))]
#[allow(dead_code)]
fn main() {
    eprintln!("This binary is a fuzz target. Build with --cfg fuzzing and cargo-fuzz.");
}
