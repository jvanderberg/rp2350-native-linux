//@ rank: 2
//@ item: impl From<X> for Y, then .into() and Y::from
//@ src: RBE 6.1
#[derive(Debug)]
struct Number { value: i32 }
impl From<i32> for Number {
    fn from(item: i32) -> Self { Number { value: item } }
}
#[derive(Debug)]
struct Wrapper(Vec<String>);
impl From<&str> for Wrapper {
    fn from(s: &str) -> Self { Wrapper(s.split(' ').map(String::from).collect()) }
}
fn main() {
    let num = Number::from(30);
    let n2: Number = 5.into();
    let w: Wrapper = "a b".into();
    println!("{:?} {:?} {:?} {}", num, n2, w, n2.value);
}
