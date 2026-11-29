//@ rank: 2
//@ item: to_vec, clone, Vec equality
//@ src: std
fn main() {
    let a = [1, 2, 3];
    let v = a.to_vec();
    let w = v.clone();
    let s = &v[1..];
    let t = s.to_vec();
    println!("{:?} {:?} {:?} {}", v, w, t, v == w);
    println!("{} {}", v != t, v < t);
    println!("{}", v == [1, 2, 3]);
}
