//@ milestone: M5

fn main() {
    let r: Result<u64, &str> = Ok(12);
    r.unwrap_err();
}
