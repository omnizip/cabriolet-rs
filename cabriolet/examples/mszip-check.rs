fn main() {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).expect("read");
        match cabriolet::Cabinet::parse(data) {
            Ok(cab) => {
                for (i, f) in cab.folders.iter().enumerate() {
                    let supported = matches!(
                        f.method,
                        cabriolet::cab::structures::CompressionMethod::None
                            | cabriolet::cab::structures::CompressionMethod::MsZip
                    );
                    match cab.folder_stream(i) {
                        Ok(stream) => println!(
                            "{} folder {} {:?}: {} bytes (supported={})",
                            path,
                            i,
                            f.method,
                            stream.len(),
                            supported
                        ),
                        Err(e) => println!("{} folder {} {:?}: ERR {}", path, i, f.method, e),
                    }
                }
            }
            Err(e) => println!("{} parse ERR {}", path, e),
        }
    }
}
