//@ rank: 2
//@ item: struct update ..other
//@ src: Book 5.1
#[derive(Debug, Clone)]
struct Config {
    name: String,
    verbose: bool,
    level: u8,
    retries: u32,
}
fn main() {
    let base = Config { name: "base".into(), verbose: false, level: 1, retries: 3 };
    let c2 = Config { verbose: true, ..base.clone() };
    let c3 = Config { name: "c3".into(), ..base };
    println!("{:?}", c2);
    println!("{:?}", c3);
}
