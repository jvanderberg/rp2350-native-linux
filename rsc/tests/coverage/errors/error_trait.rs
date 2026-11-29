//@ rank: 2
//@ item: impl std::error::Error
//@ src: RBE 18.5
use std::error::Error;
use std::fmt;
#[derive(Debug)]
struct MyError { code: i32 }
impl fmt::Display for MyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "my error {}", self.code)
    }
}
impl Error for MyError {}
fn fails() -> Result<(), MyError> {
    Err(MyError { code: 7 })
}
fn main() {
    let e = fails().unwrap_err();
    println!("{} {:?} {}", e, e, e.source().is_none());
    let s = e.to_string();
    println!("{s}");
}
