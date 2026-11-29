//@ milestone: M5
// H's reports on std-lite's PartialEq: `v == vec![..]` and `b ==
// Box::new(..)` borrow (v and b are used after), and assert_eq!/assert_ne!
// on String against &str and String.
fn main() {
    let a = String::from("a");
    assert_eq!(a, "a");
    let b = a.clone();
    assert_eq!(a, b);
    assert_ne!(a, String::from("z"));
    let v = vec![1, 2];
    let x = v == vec![1, 2];
    let bx = Box::new(5);
    let y = bx == Box::new(5);
    let s = a == String::from("a");
    println!("{} {} {} {:?} {} {}", x, y, s, v, bx, a);
}
