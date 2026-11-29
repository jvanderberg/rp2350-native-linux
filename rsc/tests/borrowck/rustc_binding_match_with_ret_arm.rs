//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/match-with-ret-arm.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    // sometimes we have had trouble finding
    // the right type for f, as we unified
    // bot and u32 here
    let f = match "1234".parse::<usize>().ok() {
        None => return (),
        Some(num) => num as u32
    };
    assert_eq!(f, 1234);
    println!("{}", f)
}
