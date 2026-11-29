//@ milestone: M6
//@ expect: accept
// User iterators (`type Item = (&'a T, &'a T)`, owned) driven by
// `for`, and a struct holding a generic closure that
// its methods call with `&mut self` state.

struct Pairs<'a> { v: &'a [i32], i: usize }

impl<'a> Iterator for Pairs<'a> {
    type Item = (&'a i32, &'a i32);
    fn next(&mut self) -> Option<(&'a i32, &'a i32)> {
        if self.i + 1 < self.v.len() {
            let r = (&self.v[self.i], &self.v[self.i + 1]);
            self.i += 1;
            Some(r)
        } else {
            None
        }
    }
}

struct Countdown { n: u32 }

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.n == 0 {
            None
        } else {
            self.n -= 1;
            Some(self.n)
        }
    }
}

struct Machine<F> { step: F, state: i32, log: Vec<i32> }

impl<F: FnMut(i32) -> i32> Machine<F> {
    fn run(&mut self, n: u32) -> i32 {
        for _ in (Countdown { n }) {
            self.state = (self.step)(self.state);
            self.log.push(self.state);
        }
        self.state
    }
}

fn pairs_kept(v: &mut Vec<i32>) -> i32 {
    let mut best: Option<(&i32, &i32)> = None;
    for (a, b) in (Pairs { v: &v[..], i: 0 }) {
        if best.is_none() || *a + *b > 0 {
            best = Some((a, b));
        }
    }
    let t = match best {
        Some((a, b)) => *a + *b,
        None => 0,
    };
    v.push(t);
    t
}

fn main() {
    let mut v = vec![1, 2, 3];
    println!("{}", pairs_kept(&mut v));
    let mut k = 0;
    let mut m = Machine { step: |s| { k += 1; s + 1 }, state: 0, log: vec![] };
    println!("{} {}", m.run(3), m.log.len());
    drop(m);
    println!("{:?} {}", v, k);
}
