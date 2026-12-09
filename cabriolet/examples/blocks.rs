fn main() {
    let path = std::env::args().nth(1).expect("path");
    let data = std::fs::read(&path).expect("read");
    let cab = cabriolet::Cabinet::parse(data).expect("parse");
    for (i, f) in cab.folders.iter().enumerate() {
        println!(
            "folder {i}: start={} blocks={} type={:#06x}",
            f.data_start, f.data_blocks, f.type_compress
        );
        match cab.folder_blocks(i) {
            Ok(blocks) => {
                for (bi, b) in blocks.iter().enumerate() {
                    println!(
                        "  block {bi}: {} bytes head={:02x?}",
                        b.len(),
                        b.get(..6).unwrap_or(&[])
                    );
                }
            }
            Err(e) => println!("  blocks ERR: {e}"),
        }
    }
}
