//@ rank: 2
//@ item: Vec, slice and array compared with array literals: `v == [..]`, `&[..][..] == v`, `&v[..] == [..]`, `assert_ne!` (G76, G3)
//@ src: std
fn main() {
    let v = vec![1, 2, 3];
    println!("{} {} {}", v == [1, 2, 3], &[1, 2, 3][..] == v, &v[..2] == [1, 2]);
    let a = [1, 2];
    println!("{} {}", a == [1, 2], a != [2, 1]);
    assert_eq!(v, [1, 2, 3]);
    assert_ne!(v, [3, 2, 1]);
    assert_eq!(v[1..], [2, 3]);
    let s: Vec<String> = vec!["x".to_string()];
    println!("{}", s == ["x"]);
}
