//@ rank: 1
//@ item: assert!, assert_eq!, assert_ne!, with messages
//@ src: Book 11.1
fn main() {
    let x = 5;
    assert!(x > 1);
    assert!(x < 10, "x was {}", x);
    assert_eq!(x + 1, 6);
    assert_ne!(x, 4, "should differ");
    assert_eq!(vec![1, 2], [1, 2]);
    println!("passed");
    assert_eq!(x * 2, 11, "doubling {}", x);
}
