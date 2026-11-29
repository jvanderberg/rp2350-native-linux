//@ milestone: M6
// A compound assignment with a reference on the right (core's
// `impl AddAssign<&i32> for i32`, every arithmetic and bit op, every
// primitive): `total += x` in `for x in v.iter()` and its kin (G20).
fn main() {
    let x: &i32 = &3;
    let mut n = 10i32;
    n += x;
    n -= x;
    n *= x;
    n /= &2;
    n %= &7;
    n <<= &1u32;
    n >>= &1u8;
    n |= &8;
    n &= &14;
    n ^= &1;
    let mut f = 1.5f64;
    f *= &2.0;
    f -= &0.5;
    let mut b = true;
    b &= &false;
    let v = vec![1u64, 2, 3];
    let mut total = 0u64;
    for x in v.iter() {
        total += x;
    }
    let r: &&u8 = &&5;
    let mut m = 1u8;
    m += *r;
    println!("{} {} {} {} {}", n, f, b, total, m);
}
