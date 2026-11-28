//@ milestone: M3
//@ expect: accept
// Moving a non-Copy payload out of an enum by value.
struct Tok {
    id: u32,
}

enum Msg {
    Data(Tok),
    Empty,
}

fn id(m: Msg) -> u32 {
    match m {
        Msg::Data(t) => t.id,
        Msg::Empty => 0,
    }
}

fn main() {
    let m = Msg::Data(Tok { id: 9 });
    let e = Msg::Empty;
    println!("{} {}", id(m), id(e));
}
