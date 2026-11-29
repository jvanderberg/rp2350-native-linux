//@ milestone: M6
// G34 (stackfall): an `as` target is a hint to a literal operand only,
// never unified into an operation's operands: `(3 - d) as u8` with an
// i32 `d`, and `d` later compared with an i32 stays i32.
fn main() {
    let d: i32 = 1;
    let x = (3 - d) as u8;
    let mut e = 1;
    let y = (3 - e) as u8;
    let lim: i32 = 5;
    if e <= lim {
        e += 300;
    }
    let z = (e * 2 + 1) as u8;
    let n = -3 as i8;
    let w = (7 / 2) as f64;
    let v = (1u64 << 40) as u32;
    let k = 200 as u8;
    println!("{} {} {} {} {} {} {} {}", x, y, e, z, n, w, v, k);
}
