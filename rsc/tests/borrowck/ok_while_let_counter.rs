//@ milestone: M3
//@ expect: accept
// A `while let` over an `Option` that is reassigned in the body.
fn next(n: i32) -> Option<i32> {
    if n < 3 { Some(n + 1) } else { None }
}

fn main() {
    let mut cur = Some(0);
    let mut seen = 0;
    while let Some(n) = cur {
        seen += n;
        cur = next(n);
    }
    println!("{}", seen);
}
