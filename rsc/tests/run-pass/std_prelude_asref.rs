//@ milestone: M6
// G121: AsRef and AsMut from the prelude, with no import (a bound, by the
// expected type, method and path calls on Box and String), while
// Option's and Result's inherent as_ref/as_mut stay theirs.
fn takes<S: AsRef<str>>(s: S) -> usize {
    s.as_ref().len()
}

fn bump<V: AsMut<[u32]>>(mut v: V) -> V {
    for x in v.as_mut() {
        *x += 1;
    }
    v
}

fn main() {
    let o: Option<String> = Some(String::from("abc"));
    let r: Option<&String> = o.as_ref();
    println!("{:?} {:?}", r, o.as_ref().map(|s| s.len()));
    let mut m: Option<u8> = Some(3);
    if let Some(x) = m.as_mut() {
        *x += 1;
    }
    println!("{:?}", m);
    let res: Result<u8, String> = Ok(1);
    println!("{:?} {:?}", res.as_ref(), res.as_ref().err());
    let s = String::from("hello");
    println!("{} {} {}", takes(&s), takes("hi"), takes(s.clone()));
    let b: &[u8] = s.as_ref();
    println!("{:?}", b);
    println!("{:?}", bump(vec![1u32, 2]));
    let mut bx = Box::new(5u32);
    *bx.as_mut() += 1;
    *Box::as_mut(&mut bx) += 1;
    let r: &u32 = bx.as_ref();
    println!("{} {}", r, Box::as_ref(&bx));
    let mut st = String::from("abc");
    let t: &mut str = st.as_mut();
    t.make_ascii_uppercase();
    println!("{}", st);
}
