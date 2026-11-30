//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a04_dyn_drop)
//@ rank: 3
//@ item: `self: Box<Self>` through Box<dyn Tr>: the callee owns and drops the box (Drop order)
trait Job { fn run(self: Box<Self>) -> u32; fn name(&self) -> &str; }
struct Loud(&'static str, u32);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
impl Job for Loud {
    fn run(self: Box<Self>) -> u32 { println!("run {}", self.0); self.1 * 2 }
    fn name(&self) -> &str { self.0 }
}
struct Quiet(Vec<u32>);
impl Job for Quiet {
    fn run(self: Box<Self>) -> u32 { self.0.into_iter().sum() }
    fn name(&self) -> &str { "quiet" }
}
fn main() {
    let jobs: Vec<Box<dyn Job>> = vec![Box::new(Loud("a", 3)), Box::new(Quiet(vec![1, 2, 3])), Box::new(Loud("b", 5))];
    let mut total = 0;
    for j in jobs { println!("{}", j.name()); total += j.run(); println!("after"); }
    println!("{}", total);
}
