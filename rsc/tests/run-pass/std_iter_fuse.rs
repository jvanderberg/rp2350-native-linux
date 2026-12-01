//@ milestone: M6
//@ std-lite: oracle-only
// G212: Iterator::fuse over an iterator that isn't fused (Some, None, Some
// again): Fuse stops at the first None from either end and never asks
// again; size_hint, count, last, nth, fold, rfold, len and collect.
struct Flaky {
    n: u32,
    calls: u32,
}

impl Iterator for Flaky {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        self.calls += 1;
        self.n += 1;
        if self.n % 3 == 0 { None } else { Some(self.n) }
    }
}

fn main() {
    let mut raw = Flaky { n: 0, calls: 0 };
    let a: Vec<Option<u32>> = (0..5).map(|_| raw.next()).collect();
    println!("raw {:?}", a);

    let mut f = Flaky { n: 0, calls: 0 }.fuse();
    let b: Vec<Option<u32>> = (0..5).map(|_| f.next()).collect();
    println!("fused {:?} {:?}", b, f.size_hint());

    let mut g = Flaky { n: 0, calls: 0 }.fuse();
    println!("nth {:?} {:?} {:?}", g.nth(1), g.nth(0), g.next());

    let v = vec![1u8, 2, 3, 4];
    let it = v.iter().map(|x| x * 10).fuse();
    let last = v.iter().map(|x| x * 10).fuse().last();
    println!("{:?} {} {:?}", it.size_hint(), it.len(), last);
    let n = v.iter().map(|x| x * 10).fuse().count();
    println!("{} {}", n, it.fold(0u32, |a, x| a + x as u32));
    let mut d = v.iter().fuse();
    println!("{:?} {:?} {:?}", d.next_back(), d.nth_back(1), d.next());
    println!("{:?} {:?}", d.next(), d.next_back());
    let r: Vec<u8> = v.iter().copied().fuse().rev().collect();
    println!("{:?} {}", r, v.iter().fuse().rfold(0u32, |a, &x| a * 10 + x as u32));

    let mut e = std::iter::empty::<u8>().fuse();
    println!("{:?} {:?} {:?}", e.next(), e.size_hint(), e.next_back());
    let s: String = "abc".chars().fuse().collect();
    println!("{}", s);
}
