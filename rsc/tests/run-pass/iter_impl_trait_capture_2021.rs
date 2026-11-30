//@ milestone: M6
// G35 (edition 2021): an `impl Trait` return captures only the lifetimes
// its bounds name, so a borrow it doesn't name ends at the call.
fn f<'a>(x: &'a str, y: &str) -> impl Iterator<Item = u8> + 'a {
    let _ = y.len();
    x.as_bytes().iter().copied()
}
fn g<'a, 'b>(x: &'a [u8], _y: &'b [u8]) -> impl Iterator<Item = &'a u8> { x.iter() }
fn h<'a>(x: &'a [u32], k: &u32) -> impl Iterator<Item = u32> + 'a {
    let _ = *k;
    x.iter().map(|v| v * 2)
}
fn main() {
    let s = String::from("abc");
    let mut t = String::from("de");
    let it = f(&s, &t);
    t.push('x');
    let n = it.count();
    let a = [1u8, 2];
    let mut b = [3u8];
    let it2 = g(&a, &b);
    b[0] = 9;
    let v = [1u32, 5];
    let mut k = 7;
    let it3 = h(&v, &k);
    k += 1;
    let w: Vec<u32> = it3.collect();
    println!("{} {} {} {} {:?} {}", n, it2.count(), t, b[0], w, k);
}
