//@ rank: 3
//@ item: impl Deref for a smart pointer of the user's own
//@ src: Book 15.2
use std::ops::{Deref, DerefMut};
struct MyBox<T>(T);
impl<T> MyBox<T> { fn new(x: T) -> MyBox<T> { MyBox(x) } }
impl<T> Deref for MyBox<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T> DerefMut for MyBox<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
fn hello(name: &str) { println!("Hello, {name}!"); }
fn main() {
    let x = 5;
    let y = MyBox::new(x);
    println!("{}", *y == 5);
    let m = MyBox::new(String::from("Rust"));
    hello(&m);
    let mut v = MyBox::new(vec![1]);
    v.push(2);
    println!("{} {:?}", m.len(), *v);
}
