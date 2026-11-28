//@ milestone: M3
//@ expect: accept
// Initialized before every break out of the loop.
fn main() {
    let x: i32;
    let mut i = 0;
    loop {
        i += 1;
        if i == 3 {
            x = i * 10;
            break;
        }
    }
    println!("{}", x);
}
