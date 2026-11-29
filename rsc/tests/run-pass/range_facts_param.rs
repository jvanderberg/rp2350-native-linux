//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: a parameter bound isn't a slice's length.
fn f(a: &[i32], end: usize) -> i32 {
    let mut s = 0;
    let mut i = 0;
    while i < end {
        s += a[i];
        println!("{}", s);
        i += 1;
    }
    s
}

fn main() {
    println!("{}", f(&[1, 2, 3], 2));
    println!("{}", f(&[1, 2, 3], 4));
}
