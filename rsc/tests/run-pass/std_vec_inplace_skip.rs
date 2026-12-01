//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// G206 (Z's fuzz find): alloc's in-place collect by index. A vec::IntoIter
// of Copy items through Map, Enumerate, Copied, Cloned and Skip, collected
// into a Vec of a T with the same align and no larger, reads size() items:
// when that is 0 no map runs, not even for a Skip's prefix. Other sources,
// adapters (Take, Rev, StepBy, Inspect, Filter, a Zip with a non-TRA side), layouts, non-Copy
// items, count and extend run the maps, as rustc. On 32 bits a &u64 is 4
// bytes, so Copied/Cloned of a Vec<&u64> into u64s is not in place (the
// oracle runs those maps; 64-bit rustc does not).
#[derive(Clone, Copy, Debug)]
struct P(#[allow(dead_code)] u32, #[allow(dead_code)] u32);

fn main() {
    for k in 2..6 {
        let v: Vec<u64> = vec![1, 2, 3];
        let r: Vec<u64> = v.into_iter().map(|x| { println!("a{} {}", k, x); x }).skip(k).collect();
        println!("{:?}", r);
    }
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("g {}", x); x }).filter(|x| *x > 1).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u32> = v.into_iter().map(|x| { println!("h {}", x); x }).skip(5).map(|x| x as u32).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().skip(1).map(|x| { println!("i {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    // same layout, different type
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<i64> = v.into_iter().map(|x| { println!("A {}", x); x as i64 }).skip(5).collect(); println!("{:?}", r);
    // smaller dest
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u32> = v.into_iter().map(|x| { println!("B {}", x); x as u32 }).skip(5).collect(); println!("{:?}", r);
    // bigger dest
    let v: Vec<u32> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("C {}", x); x as u64 }).skip(5).collect(); println!("{:?}", r);
    // smaller align same size: u64 -> [u32;2]
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<P> = v.into_iter().map(|x| { println!("D {}", x); P(x as u32, 0) }).skip(5).collect(); println!("{:?}", r);
    // non-Copy source
    let v: Vec<String> = vec!["x".into(), "y".into()];
    let r: Vec<String> = v.into_iter().map(|x| { println!("E {}", x); x }).skip(5).collect(); println!("{:?}", r);
    // enumerate then skip, same layout? (usize,u64) vs u64: different
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().enumerate().map(|(i, x)| { println!("F {}", i); x }).skip(5).collect(); println!("{:?}", r);
    // skip then map then skip
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("G {}", x); x }).skip(1).map(|x| { println!("G2 {}", x); x }).skip(5).collect(); println!("{:?}", r);
    // zip
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<(u64, u8)> = v.into_iter().map(|x| { println!("H {}", x); x }).zip([1u8, 2, 3]).skip(5).collect(); println!("{:?}", r);
    // take after skip
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("J {}", x); x }).skip(5).take(2).collect(); println!("{:?}", r);
    // copied of a vec of refs
    let a = [1u64, 2, 3];
    let v: Vec<&u64> = a.iter().collect();
    let r: Vec<u64> = v.into_iter().map(|x| { println!("K {}", x); x }).copied().skip(5).collect(); println!("{:?}", r);
    // u8 -> u8 
    let v: Vec<u8> = vec![1, 2, 3];
    let r: Vec<u8> = v.into_iter().map(|x| { println!("L {}", x); x }).skip(3).collect(); println!("{:?}", r);
    // skip exactly len with prior next
    let v: Vec<u64> = vec![1, 2, 3, 4];
    let mut it = v.into_iter(); it.next();
    let r: Vec<u64> = it.map(|x| { println!("M {}", x); x }).skip(3).collect(); println!("{:?}", r);
    // extend instead of collect
    let v: Vec<u64> = vec![1, 2, 3];
    let mut w: Vec<u64> = Vec::new();
    w.extend(v.into_iter().map(|x| { println!("N {}", x); x }).skip(5)); println!("{:?}", w);
    // empty vec
    let v: Vec<u64> = vec![];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("O {}", x); x }).skip(5).collect(); println!("{:?}", r);
    // char
    let v: Vec<u32> = vec![65, 66];
    let r: Vec<char> = v.into_iter().map(|x| { println!("R {}", x); char::from_u32(x).unwrap() }).skip(5).collect(); println!("{:?}", r);
    let a = [1u64, 2, 3];
    let v: Vec<&u64> = a.iter().collect();
    let r: Vec<u64> = v.into_iter().map(|x| { println!("cl {}", x); x }).cloned().skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("rev {}", x); x }).rev().skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("sb {}", x); x }).step_by(1).skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("ins {}", x); x }).inspect(|_| ()).skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<(u64, ())> = v.into_iter().map(|x| { println!("zu {}", x); x }).zip(std::iter::repeat(())).skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("ss {}", x); x }).skip(1).skip(5).collect(); println!("{:?}", r);
    let v: Vec<i32> = vec![1, 2, 3];
    let r: Vec<u32> = v.into_iter().map(|x| { println!("i2u {}", x); x }).map(|x| x as u32).skip(3).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: String = v.into_iter().map(|x| { println!("st {}", x); 'a' }).skip(5).collect(); println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let q: std::collections::VecDeque<u64> = v.into_iter().map(|x| { println!("Q {}", x); x }).skip(5).collect();
    println!("{:?}", q);
    for k in 0..4 {
        let v: Vec<String> = vec!["x".into(), "y".into()];
        let r: Vec<String> = v.into_iter().map(|x| { println!("E{} {}", k, x); x }).skip(k).collect();
        println!("{:?}", r);
    }
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().filter(|x| { println!("fl {}", x); true }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let n = v.into_iter().map(|x| { println!("cnt {}", x); x }).skip(5).count();
    println!("{}", n);
}
