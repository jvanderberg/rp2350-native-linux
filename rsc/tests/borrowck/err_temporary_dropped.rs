//@ milestone: M3
//@ expect: E0716
// A borrow of a temporary that dies at the end of the statement.
struct S {
    v: i32,
}

fn make(v: i32) -> S {
    S { v }
}

fn get(s: &S) -> &i32 {
    &s.v
}

fn main() {
    let r;
    r = get(&make(4));
    println!("{}", r);
}
