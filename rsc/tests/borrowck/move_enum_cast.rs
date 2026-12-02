//@ milestone: M3
//@ expect: E0382
// `as` on a non-Copy fieldless enum consumes it: the second cast uses a
// moved value.
enum M { A = 1, B = 300 }
fn main() {
    let m = M::B;
    let a = m as u16;
    let b = m as u8;
    println!("{} {}", a, b);
}
