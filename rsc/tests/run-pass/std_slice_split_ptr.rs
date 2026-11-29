//@ milestone: M6
//@ std-lite: oracle-only
// 3.7's slice methods: split_first/last(_mut), split_at_mut, as_ptr,
// as_mut_ptr, as_ptr_range (arrays too, through the unsizing deref),
// Default for &[T] and &mut [T], and mem::take of a `&mut [T]`.
use std::mem;
fn halve(v: &mut [i32]) {
    let (a, b) = v.split_at_mut(v.len() / 2);
    for x in a.iter_mut() {
        *x += 100;
    }
    if let Some((f, rest)) = b.split_first_mut() {
        *f = -*f;
        if let Some((l, _)) = rest.split_last_mut() {
            *l *= 2;
        }
    }
}
fn main() {
    let mut v = vec![1, 2, 3, 4, 5, 6];
    halve(&mut v);
    println!("{:?}", v);
    let s: &[i32] = &v;
    println!("{:?} {:?}", s.split_first(), s.split_last());
    let e: &[i32] = &[];
    println!("{:?} {:?}", e.split_first(), e.split_last());
    let mut one = [7u8];
    println!("{:?}", one.split_first_mut());
    println!("{:?}", one.split_last_mut());
    let arr = [10u16, 20, 30];
    let p = arr.as_ptr();
    let r = arr.as_ptr_range();
    let tail = arr[1..].as_ptr_range();
    println!("{} {} {} {}", unsafe { *p }, r.start == p, r.end == tail.end, r.start == tail.start);
    let mut arr2 = [1u32, 2, 3];
    let q = arr2.as_mut_ptr();
    unsafe { *q = 99 };
    println!("{:?}", arr2);
    let d: &[u8] = Default::default();
    let dm: &mut [String] = Default::default();
    println!("{} {}", d.len(), dm.len());
    let mut w = [1, 2, 3, 4];
    let mut rest: &mut [i32] = &mut w;
    let head = mem::take(&mut rest);
    head[0] = 50;
    println!("{} {:?}", rest.len(), w);
    let mut t = [5, 6, 7];
    let (x, y) = t.split_at_mut(3);
    println!("{:?} {:?}", x, y);
}
