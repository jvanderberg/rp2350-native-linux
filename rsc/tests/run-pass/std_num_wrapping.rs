//@ milestone: M6
// G172: std::num::Wrapping: + - * and their assign forms wrapping at each
// width, unary -, Display and Debug as T's (`{:?}` is `5`, not
// `Wrapping(5)`, padding passed through), .0, Eq, Ord, Default, Hash (a
// HashSet key), and a djb2 hash (the probe).
use std::collections::HashSet;
use std::num::Wrapping;

fn main() {
    let a = Wrapping(250u8);
    let b = Wrapping(10u8);
    println!("{} {}", (a + b).0, (b - a).0);
    let mut h = Wrapping(5381u32);
    for c in "hello".bytes() {
        h = h * Wrapping(33) + Wrapping(c as u32);
    }
    println!("{} {:?} [{:>12}] [{:<4?}]", h, h, h, Wrapping(7i8));
    let mut x = Wrapping(i32::MAX);
    x += Wrapping(1);
    println!("{} {}", x, -x);
    x -= Wrapping(1);
    x *= Wrapping(2);
    println!("{} {}", x, Wrapping(i64::MIN) * Wrapping(-1));
    let z: Wrapping<u16> = Wrapping::default();
    println!("{} {} {} {:?}", z, z == Wrapping(0), Wrapping(3u8) < Wrapping(200), Wrapping(5u64).max(Wrapping(9)));
    let mut s = HashSet::new();
    s.insert(Wrapping(1usize));
    s.insert(Wrapping(1usize) + Wrapping(usize::MAX) + Wrapping(1));
    println!("{}", s.len());
}
