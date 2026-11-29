//@ milestone: M6
//@ std-lite: oracle-only
// G61: to_vec and fill on a Clone bound (Strings, a generic T: Clone).
fn dup<T: Clone>(s: &[T]) -> Vec<T> {
    let mut v = s.to_vec();
    v.extend(s.to_vec());
    v
}
fn main() {
    let words = vec![String::from("ab"), String::from("c")];
    let copy = words.to_vec();
    println!("{:?} {}", copy, copy.capacity());
    println!("{:?}", dup(&words[..]));
    println!("{:?}", dup(&[1u8, 2][..]));
    let mut grid = vec![vec![0u8; 2]; 3];
    grid[1..].fill(vec![7]);
    println!("{:?}", grid);
    let mut e: [String; 0] = [];
    e.fill(String::from("unused"));
    println!("{}", e.len());
}
