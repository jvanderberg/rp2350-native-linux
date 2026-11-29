// rsc-reject (sema): calling the result of a generic call in place, when the result's type
// is the fn's type parameter F: Fn(A) -> R; rsc: error[E0308]: mismatched types: expected
// `U`, found `{integer}` (line 10). `let h = keep(..); h(1)` works, and so does a closure
// returning a closure called in place, `mk(5)(6)`.
fn keep<A, R, F: Fn(A) -> R>(f: F) -> F {
    f
}

fn main() {
    println!("{}", keep(|x: i64| x * 3)(1));
}
