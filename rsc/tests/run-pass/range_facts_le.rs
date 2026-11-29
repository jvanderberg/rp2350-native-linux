//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: `i <= len` is no fact for a[i]: the index len panics.
fn sum(a: &[i32]) -> i32 {
    let mut s = 0;
    let mut i = 0;
    while i <= a.len() {
        s += a[i];
        println!("{}", s);
        i += 1;
    }
    s
}

fn main() {
    let a = [1, 2, 3];
    println!("{}", sum(&a));
}
