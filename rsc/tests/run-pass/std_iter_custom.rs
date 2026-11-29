//@ milestone: M6
//@ std-lite: oracle-only
// A user's iterators: Iterator and DoubleEndedIterator impls of their own,
// each next logged, so the output shows how lazy each adapter is and how
// much of its input it takes.

struct Count {
    name: &'static str,
    i: u32,
    n: u32,
}

impl Iterator for Count {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        let r = if self.i < self.n {
            self.i += 1;
            Some(self.i)
        } else {
            None
        };
        println!("  {}.next -> {:?}", self.name, r);
        r
    }
}

impl DoubleEndedIterator for Count {
    fn next_back(&mut self) -> Option<u32> {
        let r = if self.i < self.n {
            self.n -= 1;
            Some(self.n + 1)
        } else {
            None
        };
        println!("  {}.back -> {:?}", self.name, r);
        r
    }
}

fn c(name: &'static str, n: u32) -> Count {
    Count { name, i: 0, n }
}

struct Fib {
    a: u64,
    b: u64,
}

impl Iterator for Fib {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let r = self.a;
        self.a = self.b;
        self.b += r;
        Some(r)
    }
}

fn main() {
    println!("skip(2) made");
    let mut s = c("a", 5).skip(2);
    println!("first: {:?}", s.next());
    println!("take(2)");
    let mut t = c("b", 5).take(2);
    println!("{:?} {:?} {:?}", t.next(), t.next(), t.next());
    println!("step_by(2)");
    let mut st = c("c", 6).step_by(2);
    println!("{:?}", st.next());
    println!("{:?}", st.next());
    println!("{:?}", st.nth(1));
    println!("zip");
    let mut z = c("d", 3).zip(c("e", 1));
    println!("{:?}", z.next());
    println!("{:?}", z.next());
    println!("chain");
    let mut ch = c("f", 1).chain(c("g", 2));
    println!("{:?}", ch.nth(1));
    println!("{:?}", ch.next());
    println!("rev");
    let mut r = c("h", 3).rev();
    println!("{:?} {:?}", r.next(), r.nth(0));
    println!("peekable");
    let mut p = c("i", 2).peekable();
    println!("{:?}", p.peek());
    println!("{:?}", p.peek());
    println!("{:?}", p.next());
    println!("count {}", c("j", 3).count());
    println!("last {:?}", c("k", 2).last());
    println!("max {:?}", c("l", 3).max());
    println!("enumerate.skip");
    let mut es = c("m", 4).enumerate().skip(1);
    println!("{:?}", es.next());
    let fibs: Vec<u64> = Fib { a: 0, b: 1 }.take(12).collect();
    println!("{:?}", fibs);
    let big: u64 = Fib { a: 0, b: 1 }.skip(10).step_by(5).take(3).sum();
    println!("{}", big);
    let mut f = Fib { a: 0, b: 1 };
    let firsts: Vec<u64> = f.by_ref().take(3).collect();
    println!("{:?} then {:?}", firsts, f.next());
}
