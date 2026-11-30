//@ rank: 1
//@ item: is_some, is_none, is_ok, is_err
//@ src: std
fn main() {
    let a = Some(1);
    let b: Option<i32> = None;
    let r: Result<i32, &str> = Ok(3);
    let e: Result<i32, &str> = Err("no");
    println!("{} {} {} {}", a.is_some(), a.is_none(), b.is_some(), b.is_none());
    println!("{} {} {} {}", r.is_ok(), r.is_err(), e.is_ok(), e.is_err());
}
