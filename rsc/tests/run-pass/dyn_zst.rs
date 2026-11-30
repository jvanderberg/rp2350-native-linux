//@ milestone: M6
// 3.4.12 (C): zero-sized types behind Box<dyn> and &dyn (no allocation to
// free), beside a sized one.
trait Op { fn run(&self, x: i32) -> i32; }
struct Neg;
struct Zero;
struct Add(i32);
impl Op for Neg { fn run(&self, x: i32) -> i32 { -x } }
impl Op for Zero { fn run(&self, _x: i32) -> i32 { 0 } }
impl Op for Add { fn run(&self, x: i32) -> i32 { x + self.0 } }
fn main() {
    let ops: Vec<Box<dyn Op>> = vec![Box::new(Neg), Box::new(Zero), Box::new(Add(5)), Box::new(Neg)];
    let mut x = 3;
    for o in ops.iter() {
        x = o.run(x);
        println!("{}", x);
    }
    let r: &dyn Op = &Zero;
    println!("{} {}", r.run(9), std::mem::size_of::<Neg>());
}
