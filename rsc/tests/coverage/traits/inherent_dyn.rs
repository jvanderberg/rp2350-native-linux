//@ rank: 4
//@ item: an inherent `impl dyn X { .. }` block
//@ src: Reference (implementations)
//@ by-design: inherent impls on dyn (dyn draft 3.4.1, until revisited)
trait Animal { fn sound(&self) -> &'static str; }
struct Cat;
impl Animal for Cat { fn sound(&self) -> &'static str { "meow" } }
impl dyn Animal {
    fn loud(&self) -> String { format!("{}!", self.sound()) }
}
fn main() {
    let a: Box<dyn Animal> = Box::new(Cat);
    println!("{}", a.loud());
}
