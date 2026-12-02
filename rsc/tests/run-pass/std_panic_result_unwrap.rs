//@ milestone: M5

fn main() {
    let r: Result<i32, &str> = Err("bad input");
    println!("before");
    r.unwrap();
}
