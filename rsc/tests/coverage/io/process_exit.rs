//@ rank: 2
//@ item: std::process::exit(2)
//@ src: Book 12.3
use std::process;
fn main() {
    println!("about to exit");
    let code = if 2 > 1 { 3 } else { 0 };
    if code != 0 {
        eprintln!("exiting with {code}");
        process::exit(code);
    }
    println!("never");
}
