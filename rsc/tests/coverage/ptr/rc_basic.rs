//@ rank: 2
//@ item: Rc::new, Rc::clone, strong_count
//@ src: Book 15.4
use std::rc::Rc;
fn main() {
    let a = Rc::new(String::from("shared"));
    println!("{}", Rc::strong_count(&a));
    let b = Rc::clone(&a);
    {
        let c = a.clone();
        println!("{} {}", Rc::strong_count(&a), c);
    }
    println!("{} {} {}", Rc::strong_count(&a), b.len(), Rc::ptr_eq(&a, &b));
}
