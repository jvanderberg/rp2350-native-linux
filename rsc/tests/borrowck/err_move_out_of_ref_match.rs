//@ milestone: M3
//@ expect: E0507
// Moving a payload out in a match on a reference's target.
struct Tok {
    id: u32,
}

enum M {
    Data(Tok),
    Empty,
}

fn id(m: &M) -> u32 {
    match *m {
        M::Data(t) => t.id,
        M::Empty => 0,
    }
}

fn main() {
    let m = M::Data(Tok { id: 3 });
    println!("{}", id(&m));
}
