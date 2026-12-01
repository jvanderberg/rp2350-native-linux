//@ milestone: M6
// B-hunt: Cow<[i32]> and Cow<'static, str>, to_mut on a Vec of Cows, to_owned of str and slices, a borrowed Cow and its clone dropped before the source is mutated
use std::borrow::Cow;
fn strip<'a>(v: &'a [i32]) -> Cow<'a, [i32]> {
    if v.iter().any(|&x| x < 0) { Cow::Owned(v.iter().copied().filter(|&x| x >= 0).collect()) } else { Cow::Borrowed(v) }
}
fn label(n: u32) -> Cow<'static, str> { if n == 0 { Cow::Borrowed("zero") } else { Cow::Owned(n.to_string()) } }
fn main() {
    let mut data = vec![1, -2, 3];
    let s = strip(&data);
    let n = s.len();
    let sum: i32 = s.iter().sum();
    drop(s);
    data.push(4);
    let t = strip(&data[..1]);
    let firsts = t.first().copied();
    let mut labels: Vec<Cow<str>> = (0..3).map(label).collect();
    labels[1].to_mut().push('x');
    let joined = labels.iter().map(|c| c.as_ref()).collect::<Vec<&str>>().join(",");
    let o: String = "abc".to_owned();
    let v: Vec<i32> = [1, 2][..].to_owned();
    let mut name = String::from("n");
    let r = Cow::Borrowed(name.as_str());
    let r2: Cow<str> = r.clone();
    let len = r2.len();
    drop(r);
    drop(r2);
    name.push('2');
    println!("{} {} {:?} {:?} {} {} {:?} {} {}", n, sum, firsts, labels, joined, o, v, len, name);
}
