//@ milestone: M5

fn main() {
    let mut v: Vec<i32> = Vec::new();
    v.push(5);
    println!("{}", v.remove(0));
    v.remove(0);
}
