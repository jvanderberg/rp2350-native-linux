//@ milestone: M6
// G76-S: a slice ref compared with a non-reference through a user impl
// (`&s[..] == w`, `w == &s[..]`): no speculative unsize, the left side
// inferred too, and an impl's eq (not the slices' builtin ==) in the IR.
#[derive(Debug)]
struct W(Vec<i32>);
impl PartialEq<W> for &[i32] {
    fn eq(&self, o: &W) -> bool { self.len() == o.0.len() && self.iter().zip(o.0.iter()).all(|(a, b)| a == b) }
}
impl<'a> PartialEq<&'a [i32]> for W {
    fn eq(&self, o: &&'a [i32]) -> bool { o == self }
}
fn main() {
    let w = W(vec![1, 2, 3]);
    let s = [1, 2, 3, 4];
    println!("{} {}", &s[..3] == w, &[1, 2, 3][..] == w);
    println!("{} {}", w == &s[..3], w != &s[..]);
    let a = [1, 2];
    let b = &[1, 2][..];
    println!("{} {}", b == &a, &a == b);
    let v = vec![1, 2];
    println!("{}", &v[..] == &v);
}
