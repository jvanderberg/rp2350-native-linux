//@ rank: 2
//@ item: strip_prefix, strip_suffix, trim_matches
//@ src: std
fn main() {
    let s = "prefix-body-suffix";
    println!("{:?} {:?}", s.strip_prefix("prefix-"), s.strip_prefix("x"));
    println!("{:?}", s.strip_suffix("-suffix"));
    println!("{}", "xxhixx".trim_matches('x'));
    println!("{}", "123abc".trim_start_matches(char::is_numeric));
    println!("{}", "abc!!!".trim_end_matches('!'));
}
