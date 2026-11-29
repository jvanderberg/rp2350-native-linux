//@ milestone: M6
// A closure captures through a Box deref (outside `move`): the box's
// fields are disjoint places, one in the closure, one read outside; a
// `move` closure takes the whole box.
fn main() {
    let mut b = Box::new((1, String::from("two")));
    let mut c = || b.0 += 1;
    let r = &b.1;
    c();
    c();
    println!("{} {}", r, b.0);
    let d = move || b.1.len() + b.0 as usize;
    println!("{}", d());
}
