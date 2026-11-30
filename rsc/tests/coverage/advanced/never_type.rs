//@ rank: 3
//@ item: continue, panic! and return as match arm values; -> ! fns
//@ src: Book 19.4
fn fail(msg: &str) -> ! {
    panic!("fatal: {msg}");
}
fn main() {
    let inputs = ["1", "x", "3"];
    let mut sum = 0;
    for s in inputs {
        let n: i32 = match s.parse() {
            Ok(n) => n,
            Err(_) => continue,
        };
        sum += n;
    }
    let v = if sum > 0 { sum } else { return };
    println!("{v}");
    let o: Option<i32> = None;
    let w = match o { Some(x) => x, None => fail("no value") };
    println!("{w}");
}
