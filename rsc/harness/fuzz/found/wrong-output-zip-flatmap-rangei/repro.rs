// A zip whose longer side is a RangeInclusive (through a printing map), then a
// flat_map, consumed by a fold (sum, count, fold): rustc stops after the shorter
// side and never calls the longer side's next again; std-lite calls it once more.
fn main() {
    let n: u32 = (1i32..=4).map(|x| { println!("a {}", x); x }).zip(10u8..13).flat_map(|_| 0u32..2).sum();
    println!("{}", n);
}
