//@ milestone: M6
//@ expect: accept
// G194: an argument that is a temporary (`x.len()`) ends the loan before the
// next argument borrows; a loan used only before the format is dead.
fn split(v: &mut [i32]) -> (&mut [i32], &mut [i32]) { let mid = v.len() / 2; v.split_at_mut(mid) }
fn main() {
    let mut v = vec![1, 2, 3, 4];
    let x = &mut v;
    x.push(5);
    println!("{} {}", x.len(), v.len());
    let (a, b) = split(&mut v);
    a[0] = b[0];
    let n = a.len() + b.len();
    println!("{} {:?} {n}", n, v);
    let mut s = String::from("k");
    let r = &mut s;
    r.push('!');
    let t = format!("{}-{}", r.len(), s);
    let w = &s;
    println!("{t} {w} {}", w.len());
}
