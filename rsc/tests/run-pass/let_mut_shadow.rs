//@ milestone: M1
fn main() {
    let x = 5;
    let x = x * 2;
    {
        let x = x + 100;
        println!("inner x = {}", x);
    }
    println!("outer x = {}", x);
    let mut y = 0;
    y = y + x;
    y = y * y;
    println!("y = {}", y);
    let z;
    if y > 50 {
        z = 1;
    } else {
        z = 2;
    }
    println!("z = {}", z);
    let s = "first";
    let s = "second";
    println!("{}", s);
}
