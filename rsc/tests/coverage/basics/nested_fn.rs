//@ rank: 3
//@ item: a fn declared inside a fn
//@ src: RBE 9
fn main() {
    fn double(x: i32) -> i32 {
        x * 2
    }
    fn fact(n: u64) -> u64 {
        if n == 0 { 1 } else { n * fact(n - 1) }
    }
    println!("{} {}", double(21), fact(10));
}
