//@ milestone: M6
// G162: std's From conversions: String from char, &String and &mut str
// (and String::from no longer an inherent fn that shadows them), Vec<u8>
// from &str and String, Option<T> from T; each through From and Into.
fn opt<T: Into<Option<u32>>>(x: T) -> u32 {
    x.into().unwrap_or(0)
}
fn main() {
    let c = 'é';
    let s = String::from(c);
    let t: String = 'x'.into();
    println!("{} {} {} {}", s, s.len(), s.capacity(), t);
    let owned = String::from("abc");
    let a = String::from(&owned);
    let mut m = String::from("mut");
    let b = String::from(m.as_mut_str());
    println!("{} {} {}", a, b, String::from(owned.clone()));
    let v: Vec<u8> = "hi".into();
    let w = Vec::from("héllo");
    let mut k = String::with_capacity(10);
    k.push_str("ab");
    let x: Vec<u8> = k.into();
    println!("{:?} {} {} {:?} {}", v, w.len(), w.capacity(), x, x.capacity());
    let h: Option<i32> = 4.into();
    let g = Option::from("s");
    println!("{:?} {:?} {} {}", h, g, opt(7u32), opt(None));
}
