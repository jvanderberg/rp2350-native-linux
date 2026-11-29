fn f(c: bool) -> i32 {
    let mut b: Box<i32> = Box::new(5);
    *b = 7;
    if c {
        let m: Box<i32> = b;
        println!("moved {}", *m);
    }
    0
}
fn main() { println!("{} {}", f(true), f(false)); }
