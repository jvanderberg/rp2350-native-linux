//@ rank: 2
//@ item: fn evens() -> impl Iterator<Item = u32>
//@ src: Book 10.2
fn evens(limit: u32) -> impl Iterator<Item = u32> {
    (0..limit).filter(|x| x % 2 == 0)
}
fn words(s: &str) -> impl Iterator<Item = &str> + '_ {
    s.split(' ').filter(|w| !w.is_empty())
}
fn main() {
    let v: Vec<u32> = evens(10).collect();
    println!("{:?} {}", v, evens(100).count());
    println!("{:?}", words("a  b c").collect::<Vec<_>>());
}
