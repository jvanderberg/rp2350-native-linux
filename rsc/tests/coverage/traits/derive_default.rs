//@ rank: 2
//@ item: #[derive(Default)], ..Default::default()
//@ src: Book C
#[derive(Debug, Default)]
struct Config { name: String, level: u8, verbose: bool, tags: Vec<String>, ratio: f64, opt: Option<i32> }
#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Mode { #[default] Fast, Slow }
fn main() {
    let c = Config::default();
    let d = Config { level: 3, ..Default::default() };
    let m: Mode = Default::default();
    println!("{:?}", c);
    println!("{:?} {:?}", d.level, m);
    let (a, b): (i32, String) = Default::default();
    println!("{a} [{b}] {}", Mode::Slow != m);
}
