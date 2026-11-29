//@ rank: 4
//@ item: extern "C" { fn abs(x: i32) -> i32; }
//@ src: Book 19.1
extern "C" {
    fn abs(input: i32) -> i32;
}
fn main() {
    unsafe {
        println!("Absolute value of -3 according to C: {}", abs(-3));
    }
}
