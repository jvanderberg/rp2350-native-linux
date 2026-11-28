//@ milestone: M3
//@ expect: accept
// A recursive function passing `&mut` down.
fn fill(a: &mut [i32], i: usize, v: i32) {
    if i >= a.len() {
        return;
    }
    a[i] = v;
    fill(a, i + 1, v * 2);
}

fn main() {
    let mut a = [0; 5];
    fill(&mut a, 0, 1);
    println!("{:?}", a);
}
