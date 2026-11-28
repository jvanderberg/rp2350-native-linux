//@ milestone: M5
//@ expect: accept
// A `T: Copy` value used twice in a generic body is copied, not moved.
#[derive(Clone, Copy)]
struct Pair<T> {
    a: T,
    b: T,
}

fn dup<T: Copy>(x: T) -> (T, T) {
    let a = x;
    let b = x;
    (a, b)
}

fn both<T: Copy>(p: Pair<T>) -> Pair<T> {
    let q = p;
    let a = p.a;
    let b = p.a;
    Pair { a: q.b, b: if true { a } else { b } }
}

fn opt<T: Copy>(o: Option<T>, d: T) -> (T, T) {
    let x = match o {
        Some(v) => v,
        None => d,
    };
    (x, d)
}

fn main() {
    let (a, b) = dup(3);
    let p = both(Pair { a: 1u8, b: 2 });
    let (c, d) = opt(Some('x'), 'y');
    println!("{} {} {} {} {} {}", a, b, p.a, p.b, c, d);
}
