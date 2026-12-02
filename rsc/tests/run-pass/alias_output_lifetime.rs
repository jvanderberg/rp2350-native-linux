//@ milestone: M6
// A type alias in a signature keeps the lifetimes written in its
// arguments: `io::Result<H<'a, T>>` with two input lifetimes (no elision
// to pick), and a `LockResult<Guard<'a, T>>` (std's Condvar::wait shape)
// next to `&self`, whose lifetime the output must not take
use std::io;

struct Sc<'e> {
    v: &'e u32,
}

struct H<'a, T> {
    r: &'a u32,
    t: T,
}

struct B;

impl B {
    fn get<'a, 'e, F, T>(self, sc: &'a Sc<'e>, f: F) -> io::Result<H<'a, T>>
    where
        F: FnOnce() -> T + 'e,
    {
        Ok(H { r: sc.v, t: f() })
    }
}

struct Poison<G> {
    guard: G,
}

type LockResult<G> = Result<G, Poison<G>>;

struct Guard<'a, T> {
    v: &'a mut T,
}

struct Cv {
    waits: u32,
}

impl Cv {
    fn wait<'a, T>(&self, g: Guard<'a, T>) -> LockResult<Guard<'a, T>> {
        if self.waits > 1 {
            Err(Poison { guard: g })
        } else {
            Ok(g)
        }
    }
}

type Pair<T> = (T, Option<T>);

fn longest<'a>(a: &'a str, b: &str) -> Pair<&'a str> {
    (a, if b.len() > a.len() { None } else { Some(a) })
}

fn take<'a>(cv: &Cv, n: &'a mut i32) -> &'a mut i32 {
    let g = match cv.wait(Guard { v: n }) {
        Ok(g) => g,
        Err(p) => p.guard,
    };
    g.v
}

fn main() {
    let x = 5;
    let s = Sc { v: &x };
    let h = B.get(&s, || 1).unwrap();
    println!("{} {}", *h.r, h.t);

    let mut n = 3;
    {
        let cv = Cv { waits: 0 };
        let r = take(&cv, &mut n);
        *r += 1;
    }
    let cv2 = Cv { waits: 2 };
    *take(&cv2, &mut n) *= 10;
    println!("{}", n);

    let p;
    {
        let other = String::from("hi");
        p = longest("hello", &other);
    }
    println!("{} {:?}", p.0, p.1);
}
