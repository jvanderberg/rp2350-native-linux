//@ milestone: M6
//@ std-lite: oracle-only
// G197 (G76 tier 2, the L-only part): `[T] == [U; N]` (`v[1..] == [2, 3]`,
// `assert_eq!(v[1..], [..])`), with != and a length mismatch. Not yet:
// `&s[..] == v`, `v == &s[..]`, `&v[..2] == [1, 2]` and across element
// types (`s[..] == ["a"]` for a [String]): typeck's side, S's G76-S.
fn main() {
    let v = vec![1, 2, 3];
    assert_eq!(v[1..], [2, 3]);
    assert_ne!(v[..], [1, 2]);
    println!("{} {} {}", v[1..] == [2, 3], v[..2] != [1, 2], v[..] == [1, 2, 3, 4]);
    let s = vec![String::from("a"), String::from("b")];
    println!("{} {}", s[..] == [String::from("a"), String::from("b")], s[1..] == [String::from("a")]);
    let e: Vec<u8> = Vec::new();
    println!("{}", e[..] == [0u8; 0]);
}
