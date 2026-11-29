//@ milestone: M2
// Panic location inside nested parens: rustc reports the outermost paren
// around the operation (the second `(` here).
fn f(b: i32) -> i32 {
    let y = (((b + 1)) * 2);
    y
}

fn main() {
    println!("{}", f(1));
    println!("{}", f(i32::MAX));
}
