//@ milestone: M5

fn main() {
    let v: Vec<i32> = Vec::new();
    let mut w = v;
    w.push(1);
    w.push(2);
    println!("{}", w[1]);
    println!("{}", w[5]);
}
