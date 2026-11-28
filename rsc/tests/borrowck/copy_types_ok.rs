//@ milestone: M3
//@ expect: accept
// Copy types are not moved.
fn take(x: i32, b: bool, r: &str) -> i32 {
    if b { x + r.len() as i32 } else { x }
}

fn main() {
    let x = 5;
    let b = true;
    let r = "abc";
    let y = take(x, b, r);
    println!("{} {} {} {}", x, b, r, y);
}
