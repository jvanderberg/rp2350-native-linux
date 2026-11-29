//@ rank: 3
//@ item: expect("msg") panic message and location
//@ src: Book 9.2
fn main() {
    let r: Result<i32, String> = Err("bad thing".into());
    println!("{}", Some(1).expect("has one"));
    let v = r.expect("expected a number");
    println!("{v}");
}
