//! Decode the LZX folder from a CAB file; report the outcome.
fn main() {
    let path = std::env::args().nth(1).expect("path");
    let idx: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .expect("idx");
    let data = std::fs::read(&path).expect("read");
    let cab = cabriolet::Cabinet::parse(data).expect("parse");
    let folder = &cab.folders[idx];
    let payloads = cab.folder_blocks(idx).expect("blocks");
    let wb = u32::from((folder.type_compress >> 8) & 0x1F);
    let out_len = cab
        .files
        .iter()
        .filter(|f| usize::from(f.folder_index) == idx)
        .map(|f| f.folder_offset as usize + f.size as usize)
        .max()
        .unwrap_or(0);
    eprintln!(
        "folder {idx}: start={} blocks={} type={:#06x} wb={wb} out_len={out_len}",
        folder.data_start, folder.data_blocks, folder.type_compress
    );
    let concatenated = payloads.concat();
    eprintln!("stream {} bytes", concatenated.len());
    let mut decoder = cabriolet::cab::lzx::LzxDecoder::new(&concatenated, wb, 0, out_len, false)
        .expect("decoder");
    match decoder.decode_folder() {
        Ok(out) => eprintln!(
            "OK {} bytes first={:02x?}",
            out.len(),
            out.get(..24).unwrap_or(&[])
        ),
        Err(e) => eprintln!("ERR {e}"),
    }
}
