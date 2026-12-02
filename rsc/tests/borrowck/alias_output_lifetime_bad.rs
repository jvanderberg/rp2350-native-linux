//@ milestone: M6
//@ expect: reject
// A type alias's arguments keep their lifetimes in a signature: the
// output `LockResult<Guard<'a, T>>` is tied to `'a`, the guard's, not to
// `&self`'s, so returning a guard borrowed from `&self` is rejected.
struct Poison<G> {
    guard: G,
}

type LockResult<G> = Result<G, Poison<G>>;

struct Guard<'a, T> {
    v: &'a T,
}

struct Cv {
    n: i32,
}

impl Cv {
    fn wait<'a>(&self, g: Guard<'a, i32>) -> LockResult<Guard<'a, i32>> {
        let _ = g;
        Ok(Guard { v: &self.n })
    }
}

fn main() {
    let x = 1;
    let cv = Cv { n: 2 };
    let _ = cv.wait(Guard { v: &x });
}
