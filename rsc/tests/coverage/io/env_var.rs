//@ rank: 3
//@ item: env::var("HOME") and its Err
//@ src: Book 12.5
use std::env;
fn main() {
    match env::var("RSC_COVERAGE_SURELY_UNSET") {
        Ok(v) => println!("set {v}"),
        Err(e) => println!("unset: {e}"),
    }
    println!("{}", env::var("RSC_COVERAGE_SURELY_UNSET").is_err());
    let ignore_case = env::var("IGNORE_CASE").is_ok();
    println!("{ignore_case}");
}
