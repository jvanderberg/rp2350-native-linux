//@ rank: 3
//@ item: a struct with a generic closure field
//@ src: Book 13.1
struct Cacher<T: Fn(u64) -> u64> {
    calc: T,
    value: Option<u64>,
}
impl<T: Fn(u64) -> u64> Cacher<T> {
    fn new(calc: T) -> Cacher<T> { Cacher { calc, value: None } }
    fn value(&mut self, arg: u64) -> u64 {
        match self.value {
            Some(v) => v,
            None => { let v = (self.calc)(arg); self.value = Some(v); v }
        }
    }
}
fn main() {
    let mut c = Cacher::new(|x| { println!("computing"); x * 3 });
    println!("{}", c.value(2));
    println!("{}", c.value(5));
}
