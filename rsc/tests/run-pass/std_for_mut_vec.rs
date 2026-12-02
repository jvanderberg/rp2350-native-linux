//@ milestone: M6
//@ std-lite: oracle-only
// `for x in &mut v` over a Vec, beside `impl Iterator for &mut I`: the
// blanket IntoIterator for an Iterator must not be a candidate for
// `&mut Vec<T>` (Vec isn't an Iterator), nor for `&mut Option` and
// `&mut Result`. Expected to fail until S's fix for 20f1deb's
// regression lands.

fn main() {
    let mut v = vec![1, 2, 3];
    for x in &mut v {
        *x *= 10;
    }
    let mut n = 0;
    for x in &v {
        n += *x;
    }
    let mut it = v.iter();
    for x in &mut it {
        if *x == 20 {
            break;
        }
    }
    println!("{:?} {} {:?}", v, n, it.next());
    let mut o = Some(4);
    for x in &mut o {
        *x += 1;
    }
    let mut r: Result<i32, ()> = Ok(7);
    for x in &mut r {
        *x *= 2;
    }
    println!("{:?} {:?}", o, r);
}
