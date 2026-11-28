//@ milestone: M3
//@ expect: accept
// A Copy enum is copied by `as`: casting it twice is fine.
#[derive(Clone, Copy)]
enum M { A = 1, B = 300 }
fn main() {
    let m = M::B;
    let a = m as u16;
    let b = m as u8;
    let c = M::A as i32;
    println!("{} {} {}", a, b, c);
}
