//@ milestone: M6
//@ std-lite: oracle-only
// G159: Hash for [T; N] (arrays as HashSet and HashMap keys; the same hash
// as the slice, length first); G161: AsRef<[T]> and AsMut<[T]> for [T; N]
// through generic bounds; G173: std::slice::from_raw_parts(_mut) over
// as_ptr/as_mut_ptr (the Book's split_at_mut).
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

fn h<T: Hash + ?Sized>(x: &T) -> u64 {
    let mut s = DefaultHasher::new();
    x.hash(&mut s);
    s.finish()
}

fn total<T: AsRef<[i32]>>(xs: T) -> i32 {
    xs.as_ref().iter().sum()
}

fn zero_first<T: AsMut<[u8]>>(mut xs: T) -> T {
    if let Some(x) = xs.as_mut().first_mut() {
        *x = 0;
    }
    xs
}

fn split_first_half(v: &mut [i32]) -> (&mut [i32], &mut [i32]) {
    let mid = v.len() / 2;
    let p = v.as_mut_ptr();
    unsafe { (std::slice::from_raw_parts_mut(p, mid), std::slice::from_raw_parts_mut(p.add(mid), v.len() - mid)) }
}

fn main() {
    let mut seen: HashSet<[i32; 2]> = HashSet::new();
    for p in [[0, 0], [1, 0], [0, 0], [0, 1]] {
        seen.insert(p);
    }
    let mut cost: HashMap<[u8; 3], u32> = HashMap::new();
    *cost.entry([1, 2, 3]).or_insert(0) += 5;
    *cost.entry([1, 2, 3]).or_insert(0) += 1;
    *cost.entry([3, 2, 1]).or_insert(0) += 2;
    println!("{} {} {:?} {:?} {:?}", seen.len(), seen.contains(&[1, 0]), cost.get(&[1, 2, 3]), cost.get(&[3, 2, 1]), cost.get(&[0, 0, 0]));
    let a = [7u16, 8, 9];
    println!("{} {}", h(&a) == h(&a[..]), h(&[0u8; 0]) == h(&[0u8; 0][..]));
    let nested: HashSet<[[u8; 2]; 2]> = [[[1, 2], [3, 4]], [[1, 2], [3, 4]]].into_iter().collect();
    println!("{}", nested.len());
    println!("{} {} {}", total(vec![1, 2]), total([3, 4]), total([0i32; 0]));
    println!("{:?} {:?}", zero_first([5u8, 6]), zero_first(vec![7u8]));
    let mut v = vec![1, 2, 3, 4, 5];
    let (x, y) = split_first_half(&mut v);
    x[0] = 9;
    y[0] = 8;
    println!("{:?} {:?}", x, y);
    println!("{:?}", v);
    let b = [10u8, 20, 30];
    let s = unsafe { std::slice::from_raw_parts(b.as_ptr().add(1), 2) };
    let e: &[u8] = unsafe { std::slice::from_raw_parts(b.as_ptr(), 0) };
    println!("{:?} {:?}", s, e);
}
