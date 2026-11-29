//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: a slice parameter reassigned in the loop: its length is no bound.
fn f(a: &[i32]) -> i32 {
    let mut a = a;
    let mut s = 0;
    for i in 0..a.len() {
        if i == 1 {
            a = &a[2..];
        }
        s += a[i];
        println!("{}", s);
    }
    s
}

fn main() {
    println!("{}", f(&[1, 2, 3, 4, 5]));
}
