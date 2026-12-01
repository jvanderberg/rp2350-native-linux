//@ milestone: M6
//@ std-lite: oracle-only
//@ std-lite: 32-bit-only
// G206 (Z's fuzz find): alloc's in-place collect by index. A vec::IntoIter
// of Copy items through Map, Enumerate, Copied, Cloned and Skip, collected
// into a Vec of a T with the same align and no larger, reads size() items:
// when that is 0 no map runs, not even for a Skip's prefix (k < len runs
// them all). std_vec_inplace_skip2 has the cases that aren't in place.
fn main() {
    for k in 2..6 {
        let v: Vec<u64> = vec![1, 2, 3];
        let r: Vec<u64> = v.into_iter().map(|x| { println!("a{} {}", k, x); x }).skip(k).collect();
        println!("{:?}", r);
    }
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().skip(1).map(|x| { println!("i {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<i64> = v.into_iter().map(|x| { println!("A {}", x); x as i64 }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().enumerate().map(|(i, x)| { println!("F {}", i); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("G {}", x); x }).skip(1).map(|x| { println!("G2 {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u8> = vec![1, 2, 3];
    let r: Vec<u8> = v.into_iter().map(|x| { println!("L {}", x); x }).skip(3).collect();
    println!("{:?}", r);
    let mut it = vec![1u64, 2, 3, 4].into_iter();
    it.next();
    let r: Vec<u64> = it.map(|x| { println!("M {}", x); x }).skip(3).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![];
    let r: Vec<u64> = v.into_iter().map(|x| { println!("O {}", x); x }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<u64> = vec![1, 2, 3];
    let q: std::collections::VecDeque<u64> = v.into_iter().map(|x| { println!("Q {}", x); x }).skip(5).collect();
    println!("{:?}", q);
    let v: Vec<u32> = vec![65, 66];
    let r: Vec<char> = v.into_iter().map(|x| { println!("R {}", x); char::from_u32(x).unwrap() }).skip(5).collect();
    println!("{:?}", r);
    let v: Vec<i32> = vec![1, 2, 3];
    let r: Vec<u32> = v.into_iter().map(|x| { println!("i2u {}", x); x }).map(|x| x as u32).skip(3).collect();
    println!("{:?}", r);
}
