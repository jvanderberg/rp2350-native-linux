//@ milestone: M6
//@ std-lite: oracle-only
// G123: a Skip (or Map) over vec's or an array's IntoIter of Copy items
// as Zip's first side: core goes by index (TrustedRandomAccessNoCoerce),
// so fold, count and last don't pull past the shorter side. Z's fuzz
// repro (wrong-output-zip-skip-intoiter), then each consumer.
fn main() {
    let n = vec![1u8, 2, 3, 4, 73, 7].into_iter().skip(4).map(|x| { println!("fx {:?}", x); x })
        .zip(6u32..7u32).map(|(_a, b)| b as u64).count();
    println!("n {}", n);
    let k = [1u8, 2, 3, 4].into_iter().skip(1).map(|x| { println!("fa {}", x); x }).zip(0u8..1).count();
    println!("k {}", k);
    let l = vec![10u32, 20, 30, 40].into_iter().map(|x| { println!("m {}", x); x }).skip(1).zip(0..2).last();
    println!("l {:?}", l);
    let s = vec![5i64, 6, 7, 8, 9].into_iter().skip(2).map(|x| { println!("g {}", x); x }).zip(['a', 'b'].iter()).fold(0, |a, (x, _)| a + x);
    println!("s {}", s);
    let mut z = vec![1u16, 2, 3].into_iter().skip(1).map(|x| { println!("h {}", x); x }).zip(0..1);
    println!("{:?} {:?} {:?}", z.next(), z.next(), z.size_hint());
}
