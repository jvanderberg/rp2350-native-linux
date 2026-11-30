//@ rank: 2
//@ item: u8::try_from(300), i32::try_from(x), impl TryFrom
//@ src: RBE 6.2
use std::convert::TryFrom;
#[derive(Debug)]
struct Even(i32);
impl TryFrom<i32> for Even {
    type Error = String;
    fn try_from(v: i32) -> Result<Self, Self::Error> {
        if v % 2 == 0 { Ok(Even(v)) } else { Err(format!("{v} is odd")) }
    }
}
fn main() {
    println!("{:?} {:?}", u8::try_from(300i32).is_err(), u8::try_from(200i32));
    let x: Result<i8, _> = 1000i64.try_into();
    println!("{}", x.is_err());
    let y: usize = 5i32.try_into().unwrap();
    println!("{y} {:?} {:?}", Even::try_from(8), Even::try_from(5));
    let z: Result<Even, _> = 4.try_into();
    println!("{:?}", z);
}
