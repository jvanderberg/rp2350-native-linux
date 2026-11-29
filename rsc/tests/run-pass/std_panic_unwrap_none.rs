//@ milestone: M5

fn main() {
    let v: Vec<i32> = Vec::new();
    let mut w = v;
    println!("{:?}", w.pop());
    let x = w.pop().unwrap();
    println!("{}", x);
}
