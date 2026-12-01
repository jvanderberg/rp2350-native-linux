//@ milestone: M6
// G128: a move closure's by-value use of `f.0`, where `f`'s type has its
// own Drop, captures all of `f` (rustc's restrict_precision_for_drop_types):
// f drops with the closure. A Copy field is still captured alone.
struct Foo(String, u32);
impl Drop for Foo {
    fn drop(&mut self) { println!("drop Foo({}, {})", self.0, self.1); }
}
struct Ch { hp: u32, name: String }
impl Drop for Ch {
    fn drop(&mut self) { println!("drop Ch {}", self.name); }
}
fn main() {
    let f = Foo(String::from("a"), 1);
    let x = move || { let s = &f.0; println!("in x: {}", s); s.len() };
    println!("x: {}", x());
    drop(x);
    println!("after x");
    let g = Foo(String::from("b"), 2);
    let y = move || g.1 + 1;
    println!("y: {}", y());
    println!("g still here: {}", g.0);
    let c = Ch { hp: 100, name: String::from("A") };
    let z = move || c.hp;
    println!("z: {}", z());
    println!("name: {}", c.name);
}
