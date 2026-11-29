//@ milestone: M5

fn main() {
    let mut v: Vec<i32> = Vec::new();
    v.push(1);
    v[0] = 2;
    v[3] = 4;
}
