fn f(mut v: Vec<i32>) -> usize {
    v.push(v[0]);
    v.len()
}
fn main() {
    let mut w: Vec<i32> = Vec::new();
    w.push(5);
    w.push(w[0]);
    w.push(w.len() as i32);
    println!("{:?} {}", w, f(w.clone()));
}
