//@ milestone: M3
// A struct holding `&'a mut [i32]`: methods that read and write through
// it, a reborrowing accessor, a struct of two such views, an enum with a
// borrowed payload, and the slice usable again once the views are gone.
struct Buf<'a> {
    data: &'a mut [i32],
    len: usize,
}

impl<'a> Buf<'a> {
    fn new(data: &'a mut [i32]) -> Buf<'a> {
        Buf { data, len: 0 }
    }

    fn push(&mut self, v: i32) -> bool {
        if self.len == self.data.len() {
            return false;
        }
        self.data[self.len] = v;
        self.len += 1;
        true
    }

    fn items(&self) -> &[i32] {
        &self.data[..self.len]
    }

    fn last_mut(&mut self) -> Option<&mut i32> {
        if self.len == 0 { None } else { Some(&mut self.data[self.len - 1]) }
    }

    fn sum(&self) -> i32 {
        let mut s = 0;
        for i in 0..self.len {
            s += self.data[i];
        }
        s
    }
}

struct Halves<'a, 'b> {
    lo: Buf<'a>,
    hi: Buf<'b>,
}

impl<'a, 'b> Halves<'a, 'b> {
    fn route(&mut self, v: i32) -> bool {
        if v < 50 { self.lo.push(v) } else { self.hi.push(v) }
    }
}

enum Slot<'a> {
    Empty,
    Full(&'a mut i32),
}

fn bump(s: Slot<'_>) -> i32 {
    match s {
        Slot::Empty => -1,
        Slot::Full(r) => {
            *r += 100;
            *r
        }
    }
}

fn fill(b: &mut Buf, from: i32) -> usize {
    let mut n = 0;
    while b.push(from + n as i32) {
        n += 1;
    }
    n
}

fn main() {
    let mut store = [0i32; 6];
    {
        let mut b = Buf::new(&mut store);
        b.push(3);
        b.push(4);
        if let Some(x) = b.last_mut() {
            *x *= 10;
        }
        println!("{:?} sum {}", b.items(), b.sum());
        let n = fill(&mut b, 7);
        println!("filled {} -> {:?}", n, b.items());
    }
    println!("{:?}", store);

    let mut lo = [0i32; 3];
    let mut hi = [0i32; 2];
    let mut h = Halves { lo: Buf::new(&mut lo), hi: Buf::new(&mut hi[..]) };
    let vals = [10, 70, 20, 80, 90, 30, 40];
    let mut dropped = 0;
    for i in 0..vals.len() {
        if !h.route(vals[i]) {
            dropped += 1;
        }
    }
    println!("lo {:?} hi {:?} dropped {}", h.lo.items(), h.hi.items(), dropped);
    println!("{} {}", lo[2], hi[1]);

    let mut k = 5;
    println!("{}", bump(Slot::Full(&mut k)));
    println!("{} {}", bump(Slot::Empty), k);
}
