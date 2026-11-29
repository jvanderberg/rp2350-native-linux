//@ rank: 1
//@ item: unwrap_or, unwrap_or_default, unwrap_or_else
//@ src: std
fn main() {
    let a: Option<i32> = None;
    let b = Some(4);
    println!("{} {} {}", a.unwrap_or(0), b.unwrap_or(0), a.unwrap_or_default());
    println!("{}", a.unwrap_or_else(|| 2 * 21));
    let r: Result<i32, String> = Err("x".into());
    println!("{} {}", r.clone().unwrap_or(-1), r.unwrap_or_default());
    let s: Option<String> = None;
    println!("[{}]", s.unwrap_or_default());
}
