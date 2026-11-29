//@ milestone: M5

fn main() {
    let mut s = String::from("aé");
    let c = s.remove(0);
    println!("{}", c);
    s.remove(1);
}
