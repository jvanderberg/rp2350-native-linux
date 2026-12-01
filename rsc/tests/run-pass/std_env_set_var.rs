//@ milestone: M6
//@ std-lite: oracle-only
// G167: env::set_var and remove_var, read back by var and var_os (the
// coverage probe's Book 12.5 config pattern), an empty value, a second
// set, and removing one never set. (A key with `=` panics with rustc's
// message, at std-lite's location: not compared here.)
use std::env;

fn level() -> String {
    env::var("RSC_TEST_LEVEL").unwrap_or_else(|_| "info".to_string())
}

fn main() {
    println!("{} {}", level(), env::var_os("RSC_TEST_LEVEL").is_none());
    env::set_var("RSC_TEST_LEVEL", "debug");
    println!("{} {:?}", level(), env::var_os("RSC_TEST_LEVEL"));
    env::set_var(String::from("RSC_TEST_LEVEL"), String::from("trace"));
    let n: u32 = env::var("RSC_TEST_N").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    env::set_var("RSC_TEST_N", "21");
    let m: u32 = env::var("RSC_TEST_N").unwrap().parse().unwrap();
    println!("{} {} {}", level(), n, m * 2);
    env::set_var("RSC_TEST_EMPTY", "");
    println!("{:?}", env::var("RSC_TEST_EMPTY"));
    env::remove_var("RSC_TEST_LEVEL");
    env::remove_var("RSC_TEST_NEVER_SET");
    println!("{} {:?}", level(), env::var("RSC_TEST_LEVEL"));
}
