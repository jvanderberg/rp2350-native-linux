// Allocation at each alignment, realloc keeping the data, alloc_zeroed,
// and Strings grown by formatting into them.
use std::alloc::{alloc, alloc_zeroed, dealloc, realloc, Layout};
use std::fmt::Write;
fn main() {
    unsafe {
        for &align in [1usize, 2, 4, 8, 16, 32, 64, 256, 4096].iter() {
            let l = Layout::from_size_align(100, align).unwrap();
            let p = alloc(l);
            for i in 0..100 { *p.add(i) = i as u8; }
            let q = realloc(p, l, 5000);
            let kept = (0..100).all(|i| *q.add(i) == i as u8);
            let r = realloc(q, Layout::from_size_align(5000, align).unwrap(), 50);
            let kept2 = (0..50).all(|i| *r.add(i) == i as u8);
            println!("align {} aligned {} {} {} kept {} {}", align, p as usize % align == 0,
                q as usize % align == 0, r as usize % align == 0, kept, kept2);
            dealloc(r, Layout::from_size_align(50, align).unwrap());
            let lz = Layout::from_size_align(333, align).unwrap();
            let z = alloc_zeroed(lz);
            println!("zeroed {} aligned {}", (0..333).all(|i| *z.add(i) == 0), z as usize % align == 0);
            dealloc(z, lz);
        }
    }
    let s = format!("{:>3000}|{}", "x", 12345);
    println!("{} {}", s.len(), &s[2990..]);
    let mut t = String::new();
    for i in 0..2000 { write!(t, "{},", i).unwrap(); }
    println!("{} {}", t.len(), &t[t.len() - 10..]);
}
