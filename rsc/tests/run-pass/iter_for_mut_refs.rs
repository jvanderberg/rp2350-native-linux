//@ milestone: M6
// `for x in &mut c` over a Vec, a HashMap, a slice and `&mut [T]`, beside
// std's `impl Iterator for &mut I` and its blanket IntoIterator.
use std::collections::HashMap;

fn bump(s: &mut [i32]) {
    for x in s {
        *x += 100;
    }
}

fn main() {
    let mut v = vec![1, 2, 3];
    for x in &mut v {
        *x += 10;
    }
    println!("{:?}", v);
    let r = &mut v;
    for x in r {
        *x *= 2;
    }
    println!("{:?}", v);
    bump(&mut v[1..]);
    println!("{:?}", v);
    for x in &mut v[..2] {
        *x -= 1;
    }
    println!("{:?}", v);
    let mut a = [5, 6];
    for x in a.iter_mut() {
        *x += 1;
    }
    println!("{:?}", a);
    let mut m = HashMap::new();
    m.insert(1, 10);
    for (_, val) in &mut m {
        *val += 5;
    }
    println!("{:?}", m.get(&1));
    let mut it = v.iter();
    let mut s = 0;
    for x in &mut it {
        s += x;
        if s > 30 {
            break;
        }
    }
    println!("{} {:?}", s, it.next());
}
