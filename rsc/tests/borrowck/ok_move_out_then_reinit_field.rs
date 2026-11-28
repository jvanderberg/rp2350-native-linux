//@ milestone: M3
//@ expect: accept
// Moving a field out and putting a new value back.
struct Tok {
    id: u32,
}

struct Holder {
    t: Tok,
    n: u32,
}

fn eat(t: Tok) -> u32 {
    t.id
}

fn main() {
    let mut h = Holder { t: Tok { id: 1 }, n: 0 };
    h.n += eat(h.t);
    h.t = Tok { id: 2 };
    h.n += eat(h.t);
    h.t = Tok { id: 3 };
    println!("{} {}", h.n, h.t.id);
}
