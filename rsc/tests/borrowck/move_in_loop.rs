//@ milestone: M3
//@ expect: E0382
// A value moved in one iteration is gone in the next.
struct Token {
    id: u32,
}

fn eat(t: Token) -> u32 {
    t.id
}

fn main() {
    let t = Token { id: 3 };
    for _ in 0..2 {
        println!("{}", eat(t));
    }
}
