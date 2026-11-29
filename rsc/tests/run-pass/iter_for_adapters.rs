//@ milestone: M6
// G26: `for` over an adapter, `&mut r`, `r.by_ref()` and `let m = &mut r`:
// the binding's type is the projection's (std's blanket IntoIterator for
// an Iterator), known before the body is checked.
fn main() {
    let v = vec![1, 2, 3, 4];
    for x in v.iter().take(2) {
        if *x == 2 {
            println!("two");
        }
    }
    let mut s = 0;
    for x in v.iter().map(|x| x * 10) {
        s += x;
    }
    for x in v.iter().filter(|x| **x % 2 == 0) {
        s += *x;
    }
    println!("{}", s);
    for (i, x) in v.iter().enumerate() {
        for (j, y) in v.iter().enumerate() {
            if i + 1 == j && *x + 1 == *y {
                s += 1;
            }
        }
    }
    println!("{}", s);
    for (a, b) in v.iter().zip(v.iter().rev()) {
        print!("{}{} ", a, b);
    }
    println!();
    for x in v.iter().chain(v.iter().take(1)) {
        print!("{} ", x);
    }
    println!();
    // (`for x in &mut r` once std has `impl Iterator for &mut I` again)
    let mut r = v.iter();
    let mut seen = 0;
    for x in r.by_ref() {
        seen += x;
        if seen > 2 {
            break;
        }
    }
    for x in r.by_ref() {
        seen += *x * 100;
    }
    println!("{}", seen);
    // Z's adapter-item, copied-adapter and filtermap-map; B's rev().next()
    println!("{}", (0u32..5).take(2).map(|x| x as u8).count());
    println!("{}", (0u32..5).map(|x| x).map(|y| y as u8 + 1).sum::<u8>());
    let w: Vec<u64> = vec![1, 2, 3];
    println!("{} {}", w.iter().copied().take(2).count(), w.iter().cloned().map(|x| x * 2).sum::<u64>());
    println!("{}", (0u64..5).filter_map(|x| if x % 2 == 0 { Some(x) } else { None }).map(|y| y as u8).count());
    println!("{:?} {:?}", v.iter().rev().next(), w.iter().rev().copied().next());
    for x in (0u8..3).rev() {
        print!("{} ", x as u16 * 300);
    }
    println!();
    let mut it = v.iter().take(2);
    while let Some(x) = it.next() {
        print!("{} ", *x);
    }
    println!();
}
