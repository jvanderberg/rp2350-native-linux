//@ rank: 4
//@ item: isqrt, ilog2, ilog10
//@ src: std
fn main() {
    println!("{} {} {}", 17u32.isqrt(), 1000u32.ilog2(), 1000u32.ilog10());
    println!("{:?}", 0u32.checked_ilog2());
}
