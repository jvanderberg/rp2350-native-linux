//@ rank: 1
//@ item: unwrap() on None, expect on Err
//@ src: Book 9.2
fn main() {
    let v: Vec<i32> = Vec::new();
    let r: Result<i32, String> = Ok(1);
    println!("{}", r.unwrap());
    let first = v.first();
    println!("{:?}", first);
    let x = first.unwrap();
    println!("{x}");
}
