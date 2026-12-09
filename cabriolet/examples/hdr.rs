fn main() {
    let data = std::fs::read(std::env::args().nth(1).expect("path")).expect("read");
    let u16le = |o: usize| u16::from_le_bytes(data[o..o + 2].try_into().unwrap());
    let u32le = |o: usize| u32::from_le_bytes(data[o..o + 4].try_into().unwrap());
    println!("size field={} actual={}", u32le(12), data.len());
    println!("coffFiles={} numFiles={}", u32le(20), u32le(24));
    println!(
        "versions={:#04x} {:#04x} numFolders={} numFiles2={} flags={:#06x} setID={:#06x} index={}",
        data[28],
        data[29],
        u16le(30),
        u16le(32),
        u16le(34),
        u16le(36),
        u16le(38)
    );
    println!("bytes 36..48: {:02x?}", &data[36..48]);
}
