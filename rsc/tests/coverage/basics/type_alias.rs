//@ rank: 3
//@ item: type Km = i32;, a generic alias
//@ src: Book 19.3
type Kilometers = i32;
type Pair<T> = (T, T);
type Res<T> = Result<T, String>;
fn swap(p: Pair<i32>) -> Pair<i32> {
    (p.1, p.0)
}
fn check(x: i32) -> Res<i32> {
    if x > 0 { Ok(x) } else { Err(format!("bad {x}")) }
}
fn main() {
    let d: Kilometers = 5;
    println!("{}", d + 3);
    println!("{:?}", swap((1, 2)));
    println!("{:?} {:?}", check(1), check(-1));
}
