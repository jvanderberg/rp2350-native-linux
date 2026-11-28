//@ milestone: M2
fn main() {
    let a = 2 + 2;
    assert!(a == 4);
    assert_eq!(a, 4);
    assert_ne!(a, 5);
    println!("asserts passed");
    let b = a * 3;
    assert_eq!(b, 13, "b was {}", b);
}
