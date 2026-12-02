//@ milestone: M5

fn main() {
    let o: Option<u8> = None;
    println!("before");
    o.expect("the value was missing");
}
