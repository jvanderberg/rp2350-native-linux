//@ milestone: M6
//@ expect: accept
//@ known: S: G73 (rs.arr_iter.N's output slots are 'static when the array's elements hold references)
// `for` over an array whose elements hold references, by reference, by
// `&mut` and by value.

fn names() -> usize {
    let a = ["x", "yy"];
    let mut n = 0;
    for s in &a {
        n += s.len();
    }
    for s in a {
        n += s.len();
    }
    n
}

fn refs(v: &Vec<i32>) -> i32 {
    let (x, y) = (1, 2);
    let mut a = [&x, &y, &v[0]];
    let mut t = 0;
    for r in &a {
        t += **r;
    }
    for r in &mut a {
        *r = &x;
    }
    for r in a.iter() {
        t += **r;
    }
    t
}

fn borrowed<'a>(words: [&'a str; 2]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for w in &words {
        out.push(*w);
    }
    out
}

fn main() {
    println!("{} {}", names(), refs(&vec![3]));
    println!("{:?}", borrowed(["p", "q"]));
}
