//@ milestone: M5
//@ expect: accept
// Lifetimes and type arguments written at a call that hold: the callee's
// (early-bound) lifetimes and type parameters are what's written; an
// impl's lifetimes are left to inference.
struct P<'p> {
    r: &'p u32,
}

impl<'p> P<'p> {
    fn pick<'q, U: Copy>(&self, other: &'q u32, u: U) -> (&'p u32, &'q u32, U) {
        (self.r, other, u)
    }
}

fn keep<'x, 'y: 'x, T: 'x>(a: &'x u32, b: &'y u32, t: T) -> (&'x u32, T) {
    if *b > *a { (b, t) } else { (a, t) }
}

fn need_static<T: 'static>(t: T) -> T {
    t
}

fn caller<'a>(x: &'a u32) -> u32 {
    let local = 3;
    let p = P { r: x };
    let (r, _) = keep::<'_, 'a, &'a u32>(&local, x, x);
    let (s, t, u) = p.pick::<&'static str>(&local, "u");
    let (v, w, _) = P::pick::<u8>(&p, x, 1);
    let z = need_static::<&'static str>("z");
    *r + *s + *t + *v + *w + u.len() as u32 + z.len() as u32
}

fn main() {
    let x = 4;
    println!("{}", caller(&x));
}
