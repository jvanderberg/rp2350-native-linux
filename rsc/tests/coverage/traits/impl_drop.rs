//@ rank: 2
//@ item: impl Drop, drop order at scope end
//@ src: Book 15.3
struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
fn main() {
    let _a = Noisy("a");
    {
        let _b = Noisy("b");
        println!("inner");
    }
    let v = vec![Noisy("v1"), Noisy("v2")];
    let _c = Noisy("c");
    drop(v);
    println!("end");
}
