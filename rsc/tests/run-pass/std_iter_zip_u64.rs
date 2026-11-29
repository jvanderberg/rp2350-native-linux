//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// Range<u64> and Range<i64> in a Zip: TrustedLen but not
// TrustedRandomAccess on 32 bits (core's TRA ranges are the types no
// wider than usize), so `next` asks the first side once more and fold
// doesn't.

fn f(t: &str, x: u32) -> u32 {
    print!("{}{} ", t, x);
    x
}

fn main() {
    println!("| u64 next {:?}", { let mut z = (1u64..6).map(|x| f("w", x as u32)).zip(10u32..12); (z.next(), z.next(), z.next()) });
    println!("| u64 count {}", (1u64..6).map(|x| f("w", x as u32)).zip(10u32..12).count());
    println!("| i64 nth {:?}", (1i64..6).map(|x| f("i", x as u32)).zip(10u32..12).nth(2));
    println!("| u32 nth {:?}", (1u32..6).map(|x| f("u", x)).zip(10u32..12).nth(2));
}
