//@ rank: 4
//@ item: iter::repeat, once, empty, from_fn, successors
//@ src: std
use std::iter;
fn main() {
    let a: Vec<i32> = iter::repeat(7).take(3).collect();
    let b: Vec<i32> = iter::once(1).chain(iter::empty()).collect();
    let mut n = 0;
    let c: Vec<i32> = iter::from_fn(|| { n += 1; if n < 4 { Some(n * n) } else { None } }).collect();
    let d: Vec<u32> = iter::successors(Some(1u32), |x| if *x < 100 { Some(x * 3) } else { None }).collect();
    println!("{:?} {:?} {:?} {:?}", a, b, c, d);
    let e: Vec<String> = iter::repeat_with(|| "x".to_string()).take(2).collect();
    println!("{:?}", e);
}
