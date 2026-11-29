// mulo.c: overflowing_mul's flag on u64 and i64, for every pair of edge
// values and their negations.
const E: [u64; 14] = [
    0, 1, 2, 3, 0x7fffffff, 0x80000000, 0xffffffff, 0x100000000,
    0x100000001, 3037000499, 3037000500, 0xb504f334,
    0x5555555555555555, 0x7fffffffffffffff,
];
fn main() {
    let n = E.len();
    for i in 0..2 * n {
        for j in 0..2 * n {
            let a = if i < n { E[i] } else { E[i - n].wrapping_neg() };
            let b = if j < n { E[j] } else { E[j - n].wrapping_neg() };
            let u = a.overflowing_mul(b).1 as u32;
            let s = (a as i64).overflowing_mul(b as i64).1 as u32;
            println!("{} {} {} {}", a, b, u, s);
        }
    }
}
