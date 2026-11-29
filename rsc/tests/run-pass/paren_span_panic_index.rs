//@ milestone: M2
// An index out of bounds inside parens reports the `(`.
fn f(a: [i32; 3], i: usize) -> i32 {
    (a[i]) + 0
}

fn main() {
    println!("{}", f([1, 2, 3], 2));
    println!("{}", f([1, 2, 3], 5));
}
