//@ milestone: M3
//@ expect: accept
// Match arms borrowing different fields mutably.
struct Pair {
    a: i32,
    b: i32,
}

fn bump(p: &mut Pair, which: bool) {
    let r = match which {
        true => &mut p.a,
        false => &mut p.b,
    };
    *r += 1;
}

fn main() {
    let mut p = Pair { a: 1, b: 2 };
    bump(&mut p, true);
    bump(&mut p, false);
    println!("{} {}", p.a, p.b);
}
