//@ milestone: M3
//@ expect: E0382
// Using an enum after a match moved its payload.
struct Tok {
    id: u32,
}

enum M {
    Data(Tok),
    Empty,
}

fn main() {
    let m = M::Data(Tok { id: 1 });
    let n = match m {
        M::Data(t) => t.id,
        M::Empty => 0,
    };
    match m {
        M::Data(t) => println!("{} {}", n, t.id),
        M::Empty => {}
    }
}
