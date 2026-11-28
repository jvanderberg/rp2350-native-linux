//@ milestone: M3
//@ expect: accept
// `ref` and `ref mut` bindings in match patterns.
struct P {
    a: i32,
    b: i32,
}

fn main() {
    let mut p = P { a: 1, b: 2 };
    match p {
        P { ref mut a, ref b } => {
            *a += *b;
        }
    }
    let P { ref a, .. } = p;
    println!("{} {}", a, p.b);
}
