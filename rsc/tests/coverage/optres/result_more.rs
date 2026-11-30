//@ rank: 2
//@ item: unwrap_or_else, or_else, unwrap_or_default, is_ok_and, expect
//@ src: std
fn main() {
    let e: Result<i32, String> = Err("boom".into());
    let o: Result<i32, String> = Ok(7);
    println!("{}", e.clone().unwrap_or_else(|m| m.len() as i32));
    println!("{:?}", e.clone().or_else(|_| Ok::<i32, String>(0)));
    println!("{} {}", o.clone().unwrap_or_default(), e.clone().unwrap_or_default());
    println!("{} {}", o.clone().is_ok_and(|x| x > 5), e.is_err_and(|m| m.is_empty()));
    println!("{}", o.expect("should be ok"));
}
