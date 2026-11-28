//@ milestone: M3
//@ expect: accept
// `[head, tail @ ..]` on `&mut [T]`: the head and the rest are disjoint.
fn bump_rest(s: &mut [i32]) {
    if let [head, tail @ ..] = s {
        for i in 0..tail.len() {
            tail[i] += *head;
        }
        *head = 0;
    }
}

fn main() {
    let mut a = [5, 1, 2];
    bump_rest(&mut a);
    println!("{:?}", a);
}
