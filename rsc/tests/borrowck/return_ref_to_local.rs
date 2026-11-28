//@ milestone: M3
//@ expect: E0515
fn make() -> &'static i32 {
    let x = 5;
    &x
}

fn main() {
    println!("{}", make());
}
