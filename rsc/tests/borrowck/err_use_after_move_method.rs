//@ milestone: M3
//@ expect: E0382
// Using a value after a method consumes it.
struct Tok {
    id: u32,
}

impl Tok {
    fn into_id(self) -> u32 {
        self.id
    }
}

fn main() {
    let t = Tok { id: 4 };
    let a = t.into_id();
    let b = t.into_id();
    println!("{} {}", a, b);
}
