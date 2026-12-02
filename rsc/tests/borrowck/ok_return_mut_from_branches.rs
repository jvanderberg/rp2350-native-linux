//@ milestone: M3
//@ expect: accept
// Returning `&mut` to different fields from different branches.
struct S {
    a: i32,
    b: i32,
}

fn pick(s: &mut S, first: bool) -> &mut i32 {
    if first {
        return &mut s.a;
    }
    &mut s.b
}

fn main() {
    let mut s = S { a: 1, b: 2 };
    *pick(&mut s, true) += 10;
    *pick(&mut s, false) += 20;
    println!("{} {}", s.a, s.b);
}
