//@ rank: 3
//@ item: `env::var(..)` with a default (`unwrap_or_else`, `ok().and_then(parse)`), `env::var_os`, `set_var` then read (G110)
//@ src: Book 12.5
use std::env;
fn main() {
    let level = env::var("RSC_COVERAGE_SURELY_UNSET").unwrap_or_else(|_| "info".to_string());
    let n: u32 = env::var("RSC_COVERAGE_SURELY_UNSET").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    println!("{} {} {}", level, n, env::var_os("RSC_COVERAGE_SURELY_UNSET").is_none());
    env::set_var("RSC_COVERAGE_SET", "7");
    let m: u32 = env::var("RSC_COVERAGE_SET").unwrap().parse().unwrap();
    println!("{}", m * 2);
    env::remove_var("RSC_COVERAGE_SET");
    println!("{}", env::var("RSC_COVERAGE_SET").is_err());
}
