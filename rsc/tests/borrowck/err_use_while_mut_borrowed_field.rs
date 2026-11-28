//@ milestone: M3
//@ expect: E0503
// Copying a field while the struct is mutably borrowed.
struct S {
    a: i32,
}

fn main() {
    let mut s = S { a: 1 };
    let r = &mut s;
    let x = s.a;
    r.a += x;
    println!("{}", s.a);
}
