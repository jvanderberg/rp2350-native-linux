//@ milestone: M6
//@ std-lite: oracle-only
// slice and Vec iterators by hand (next in a loop, before `for` over
// iterators): iter, iter_mut, next_back interleaved with next, nth,
// len, as_slice, and Vec's IntoIter, its drop of what's left.

struct Noisy {
    id: i32,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.id);
    }
}

fn main() {
    let v = vec![10, 20, 30, 40, 50];
    let mut it = v.iter();
    loop {
        match it.next() {
            Some(x) => print!("{} ", x),
            None => break,
        }
    }
    println!();
    let mut it = v.iter();
    println!("{:?} {:?} {}", it.next(), it.next_back(), it.len());
    println!("{:?} {:?}", it.as_slice(), it.size_hint());
    println!("{:?} {:?} {:?}", it.nth(1), it.next(), it.next_back());
    println!("{:?} {:?}", it.next(), it.len());
    let mut it = v.iter();
    println!("{:?} {:?} {:?}", it.nth(10), it.next(), it.len());
    let mut it = v.iter();
    println!("{:?} {:?}", it.nth_back(1), it.as_slice());

    let mut w = vec![1, 2, 3, 4];
    {
        let mut it = w.iter_mut();
        loop {
            match it.next() {
                Some(x) => *x *= 10,
                None => break,
            }
        }
    }
    {
        let mut it = w.iter_mut();
        if let Some(x) = it.next_back() {
            *x += 1;
        }
        if let Some(x) = it.nth(1) {
            *x += 2;
        }
    }
    println!("{:?}", w);

    // items that are references (the iterator compares pointers to them)
    let words = vec!["a", "bc", "def"];
    let mut it = words.iter();
    println!("{:?} {:?} {:?} {:?}", it.next(), it.next_back(), it.next(), it.next());

    // zero-sized items
    let u = vec![(), (), ()];
    let mut it = u.iter();
    println!("{:?} {:?} {} {:?}", it.next(), it.next_back(), it.len(), it.nth(3));

    // Vec's IntoIter: taken from both ends, the rest dropped with it
    let mut n = Vec::new();
    for i in 0..5 {
        n.push(Noisy { id: i });
    }
    // (the type written out until rsc normalizes `into_iter()`'s
    // projection, gap G2)
    let mut it: std::vec::IntoIter<Noisy> = n.into_iter();
    let a = it.next();
    let b = it.next_back();
    println!("took {} {} left {}", a.as_ref().unwrap().id, b.as_ref().unwrap().id, it.len());
    drop(b);
    println!("drop the iterator");
    drop(it);
    println!("drop a");
    drop(a);

    let strs = vec![String::from("x"), String::from("yy"), String::from("zzz")];
    let mut it: std::vec::IntoIter<String> = strs.into_iter();
    let mut total = 0;
    loop {
        match it.next_back() {
            Some(s) => total += s.len(),
            None => break,
        }
    }
    println!("{}", total);
}
