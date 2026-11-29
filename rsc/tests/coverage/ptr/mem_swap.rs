//@ rank: 2
//@ item: mem::swap, mem::replace, mem::take
//@ src: std
use std::mem;
fn main() {
    let mut a = 1;
    let mut b = 2;
    mem::swap(&mut a, &mut b);
    let mut v = vec![1, 2];
    let old = mem::replace(&mut v, vec![9]);
    let mut s = String::from("taken");
    let t = mem::take(&mut s);
    println!("{a} {b} {:?} {:?} [{s}] {t}", old, v);
    let mut x = Some(3);
    let y = mem::take(&mut x);
    println!("{:?} {:?}", x, y);
}
