//@ milestone: M5
// Clone: compiler-known for Copy types, tuples, arrays and derived ADTs;
// a user impl; through a `T: Clone` bound.
#[derive(Clone, Debug)]
struct Pair<T> {
    a: T,
    b: T,
}

#[derive(Clone, Debug)]
enum Shape {
    Dot,
    Line(u32, u32),
    Named { tag: u8, size: Pair<u16> },
}

struct Counted {
    n: u32,
}

impl Clone for Counted {
    fn clone(&self) -> Counted {
        println!("cloning {}", self.n);
        Counted { n: self.n + 100 }
    }
}

#[derive(Clone)]
struct Holder {
    c: Counted,
    t: (Counted, u8),
    arr: [Counted; 2],
}

fn twice<T: Clone>(x: &T) -> (T, T) {
    (x.clone(), x.clone())
}

fn main() {
    let x = 5u8;
    let y = x.clone();
    println!("{} {}", x, y);
    let p = Pair { a: 1i32, b: 2 };
    let q = p.clone();
    println!("{:?} {:?}", p, q);
    let shapes = [Shape::Dot, Shape::Line(3, 4), Shape::Named { tag: 7, size: Pair { a: 8, b: 9 } }];
    let copies = shapes.clone();
    println!("{:?}", copies);
    let c = Counted { n: 1 };
    let d = c.clone();
    println!("{} {}", c.n, d.n);
    let h = Holder { c: Counted { n: 2 }, t: (Counted { n: 3 }, 4), arr: [Counted { n: 5 }, Counted { n: 6 }] };
    let h2 = h.clone();
    println!("{} {} {} {} {}", h2.c.n, h2.t.0.n, h2.t.1, h2.arr[0].n, h2.arr[1].n);
    let (a, b) = twice(&Pair { a: 'x', b: 'y' });
    println!("{:?} {:?}", a, b);
    let (e, f) = twice(&Counted { n: 7 });
    println!("{} {}", e.n, f.n);
    let t = (1u8, Counted { n: 8 }).clone();
    println!("{} {}", t.0, t.1.n);
    let r = &p;
    let s: Pair<i32> = r.clone();
    println!("{:?}", s);
}
