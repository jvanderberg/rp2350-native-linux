//@ rank: 2
//@ item: const items, including expressions and arrays
//@ src: Book 3.1
const MAX_POINTS: u32 = 100_000;
const SECONDS_IN_HOUR: u32 = 60 * 60;
const NAMES: [&str; 3] = ["a", "b", "c"];
const GREETING: &str = "hi";
fn main() {
    println!("{MAX_POINTS} {SECONDS_IN_HOUR} {GREETING}");
    for n in NAMES.iter() {
        print!("{n}");
    }
    println!();
    const LOCAL: i64 = -1;
    println!("{}", LOCAL * 3);
}
