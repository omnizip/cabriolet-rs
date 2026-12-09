fn main() {
    let lengths = [0usize, 0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 2];
    let mut total = 0usize;
    for &len in lengths.iter().take(20) {
        if len > 0 && len <= 6 {
            total += 1usize << (6 - len);
        }
    }
    println!("kraft total={} target={} complete={}", total, 1 << 6, total == 1 << 6);
}
