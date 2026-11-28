//@ milestone: M2
const LIMIT: u32 = 10;
const SQUARES: [u32; 5] = [0, 1, 4, 9, 16];
const NAME: &str = "rsc";
const DOUBLE: u32 = LIMIT * 2 + 1;
const MASK: u64 = (1 << 33) - 1;
const PI: f64 = 3.25;
const ENABLED: bool = true;
static GREETING: &str = "hello from a static";

fn below_limit(n: u32) -> bool {
    n < LIMIT
}

fn main() {
    println!("{} {} {}", LIMIT, DOUBLE, MASK);
    let mut t = 0;
    for i in 0..SQUARES.len() {
        t += SQUARES[i];
    }
    println!("{} {}", t, SQUARES[4]);
    println!("{} {}", NAME, NAME.len());
    println!("{} {} {}", below_limit(9), below_limit(10), ENABLED);
    println!("{}", PI * 2.0);
    println!("{}", GREETING);
    const LOCAL: i32 = -5;
    println!("{}", LOCAL * LOCAL);
}
