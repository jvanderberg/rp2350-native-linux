//@ milestone: M6
// 3.4.12: a trait's default method through a dyn, one impl overriding it;
// the default calls the required methods through Self.
trait Greet {
    fn who(&self) -> String;
    fn hello(&self) -> String { format!("hello, {}", self.who()) }
    fn times(&self, n: usize) -> String { let mut s = String::new(); for _ in 0..n { s.push_str(&self.hello()); s.push(';'); } s }
}
struct En;
struct Fr(&'static str);
impl Greet for En { fn who(&self) -> String { String::from("world") } }
impl Greet for Fr {
    fn who(&self) -> String { String::from(self.0) }
    fn hello(&self) -> String { format!("bonjour, {}", self.who()) }
}
fn main() {
    let gs: [&dyn Greet; 2] = [&En, &Fr("monde")];
    for g in gs.iter() {
        println!("{} / {}", g.hello(), g.times(2));
    }
}
