#[derive(Clone, Copy)]
struct P(i32, i32);
impl PartialEq for P {
    fn eq(&self, o: &Self) -> bool { println!("eq"); self.0 == o.0 }
    fn ne(&self, o: &Self) -> bool { println!("ne"); self.1 != o.1 }
}
fn main() {
    let a = [P(1, 1), P(1, 2)];
    let b = [P(1, 1), P(1, 3)];
    println!("arr == {}", a == b);
    println!("arr != {}", a != b);
    let n = [P(1, 1)];
    println!("self == {}", n == n);
    let t = (P(1, 1), 0);
    println!("tuple != {}", t != (P(1, 2), 0));
}
