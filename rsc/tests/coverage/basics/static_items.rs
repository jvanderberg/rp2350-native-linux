//@ rank: 3
//@ item: static items (immutable)
//@ src: Book 19.1
static HELLO: &str = "Hello";
static LIMITS: [i32; 3] = [1, 10, 100];
fn main() {
    println!("{HELLO}");
    let total: i32 = LIMITS.iter().sum();
    println!("{}", total);
    println!("{}", LIMITS[2]);
}
