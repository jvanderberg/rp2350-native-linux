//@ milestone: M5

fn main() {
    let r: Result<i32, i32> = Err(-4);
    r.expect("reading");
}
