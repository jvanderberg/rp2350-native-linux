//@ milestone: M6
//@ std-lite: oracle-only
// G63: `a..`, `..b`, `..` and `..=b` as values (R2): RangeFrom's
// iterator, contains, Debug, slice get; G71: Vec::drain by each range
// form (P34), from both ends, dropped part-way.
// (std::ops::Bound and RangeBounds by path wait on S's ops binding.)
#[derive(Debug)]
struct Noisy(u32);

impl Drop for Noisy {
    fn drop(&mut self) {
        print!("d{} ", self.0);
    }
}

fn main() {
    let mut v: Vec<u32> = (10..20).collect();
    let mid: Vec<u32> = v.drain(1..3).collect();
    println!("{:?} {:?}", mid, v);
    let at = 5;
    let tail: Vec<u32> = v.drain(at..).collect();
    println!("{:?} {:?}", tail, v);
    let head: Vec<u32> = v.drain(..2).rev().collect();
    println!("{:?} {:?}", head, v);
    let one: Vec<u32> = v.drain(..=0).collect();
    println!("{:?} {:?}", one, v);
    let all = v.drain(..).count();
    println!("{} {:?} {}", all, v, v.is_empty());
    // a Drain dropped part-way: the rest dropped in order, the tail kept
    let mut n: Vec<Noisy> = (0..6).map(Noisy).collect();
    {
        let mut d = n.drain(1..5);
        let a = d.next().unwrap();
        let b = d.next_back().unwrap();
        println!("took {} {} left {:?}", a.0, b.0, d.len());
    }
    println!();
    println!("{:?}", n.iter().map(|x| x.0).collect::<Vec<_>>());
    drop(n);
    println!();
    // RangeFrom as an iterator
    let names = ["a", "b", "c"];
    for (i, s) in (1..).zip(names.iter()) {
        print!("{}{} ", s, i);
    }
    println!();
    let mut r = 5u8..;
    println!("{:?} {:?} {:?}", r.next(), r.nth(3), r);
    println!("{:?}", (0..).step_by(3).take(4).collect::<Vec<u32>>());
    // contains, Debug, equality
    let from = 3..;
    let to = ..3;
    let toi = ..=3;
    println!("{} {} {} {}", from.contains(&3), to.contains(&3), toi.contains(&3), from == (3..));
    println!("{:?} {:?} {:?} {:?}", from, to, toi, ..);
    // slice get by each form
    let s = [1, 2, 3, 4];
    println!("{:?} {:?} {:?} {:?} {:?}", s.get(2..), s.get(..1), s.get(..=4), s.get(5..), s.get(..));
}
