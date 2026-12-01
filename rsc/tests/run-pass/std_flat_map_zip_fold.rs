//@ milestone: M6
//@ std-lite: oracle-only
// G233 (Z's fuzz find): a FlatMap or Flatten consumed by fold, sum,
// count or last folds its outer iterator (core's FlattenCompat
// iter_fold), so a TrustedLen Zip in it takes exactly the shorter side's
// pairs: the longer `..=` side's next isn't called once more. Also a
// partly used front, and flatten over the same zip.
fn side(x: i32) -> i32 {
    println!("a {}", x);
    x
}

fn main() {
    let n: u32 = (1i32..=4).map(side).zip(10u8..13).flat_map(|_| 0u32..2).sum();
    println!("sum {}", n);
    let c = (1i32..=4).map(side).zip(10u8..13).flat_map(|_| 0u32..2).count();
    println!("count {}", c);
    let f = (1i32..=4).map(side).zip(10u8..13).flat_map(|_| 0u32..2).fold(0, |s, x| s + x);
    println!("fold {}", f);
    let l = (1i32..=4).map(side).zip(10u8..13).flat_map(|(a, b)| a..b as i32).last();
    println!("last {:?}", l);
    let s2: u32 = (1u8..=4).map(|x| side(x as i32)).zip(10u8..13).flat_map(|_| 0u32..2).sum();
    println!("u8 {}", s2);
    let mut it = (1i32..=5).map(side).zip(0u8..3).flat_map(|(a, _)| vec![a, a * 10]);
    println!("next {:?}", it.next());
    let rest: i32 = it.sum();
    println!("rest {}", rest);
    let fl: i32 = (1i32..=4).map(side).zip(10u8..12).map(|(a, _)| [a, -a]).flatten().map(|x| x * 2).sum();
    println!("flatten {}", fl);
    let fc = (1i32..=3).map(side).zip(0u8..2).map(|(a, _)| 0..a).flatten().count();
    println!("flatten count {}", fc);
    let e: u32 = (1i32..=4).map(side).zip(10u8..13).flat_map(|_| 0u32..0).sum();
    println!("empty {}", e);
}
