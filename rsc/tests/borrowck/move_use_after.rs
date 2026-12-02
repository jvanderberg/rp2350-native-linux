//@ milestone: M3
//@ expect: E0382
// Use after move.
struct Big {
    n: i32,
}

fn take(b: Big) -> i32 {
    b.n
}

fn main() {
    let b = Big { n: 1 };
    let x = take(b);
    println!("{} {}", x, b.n);
}
