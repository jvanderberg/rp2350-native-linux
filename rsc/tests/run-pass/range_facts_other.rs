//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: one slice's length is no bound for another.
fn f(a: &[i32], b: &[i32]) -> i32 {
    let mut s = 0;
    for i in 0..a.len() {
        s += b[i];
        println!("{}", s);
    }
    s
}

fn main() {
    println!("{}", f(&[1, 2], &[5, 6, 7]));
    println!("{}", f(&[1, 2, 3, 4], &[5, 6, 7]));
}
