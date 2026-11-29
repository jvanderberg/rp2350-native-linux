//@ rank: 1
//@ item: match on Result
//@ src: Book 9.2
fn divide(a: i32, b: i32) -> Result<i32, String> {
    if b == 0 {
        Err(String::from("division by zero"))
    } else {
        Ok(a / b)
    }
}
fn main() {
    for (a, b) in [(10, 2), (1, 0)] {
        match divide(a, b) {
            Ok(q) => println!("{a}/{b} = {q}"),
            Err(e) => println!("error: {e}"),
        }
    }
    let r: Result<u8, _> = "256".parse::<u8>();
    match r { Ok(v) => println!("{v}"), Err(ref e) => println!("{}", e) }
}
