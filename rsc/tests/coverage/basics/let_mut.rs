//@ rank: 1
//@ item: let, let mut, reassignment
//@ src: Book 3.1
fn main() {
    let x = 5;
    let mut y = x;
    println!("x = {x}, y = {y}");
    y = 6;
    y += x;
    println!("y = {}", y);
    let z;
    if y > 10 { z = "big"; } else { z = "small"; }
    println!("{z}");
}
