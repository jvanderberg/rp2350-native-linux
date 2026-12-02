//@ milestone: M3
//@ expect: accept
// Reading one field while another is mutably borrowed.
struct S {
    a: i32,
    b: i32,
}

fn main() {
    let mut s = S { a: 1, b: 2 };
    let ra = &mut s.a;
    let b = s.b;
    *ra += b;
    println!("{} {}", s.a, s.b);
}
