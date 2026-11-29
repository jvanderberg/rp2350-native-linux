//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/inferred-suffix-in-pattern-range.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
pub fn main() {
    let x = 2;
    let x_message = match x {
      0 ..= 1    => { "not many".to_string() }
      _          => { "lots".to_string() }
    };
    assert_eq!(x_message, "lots".to_string());

    let y = 2;
    let y_message = match y {
      0 ..= 1    => { "not many".to_string() }
      _          => { "lots".to_string() }
    };
    assert_eq!(y_message, "lots".to_string());

    let z = 1u64;
    let z_message = match z {
      0 ..= 1    => { "not many".to_string() }
      _          => { "lots".to_string() }
    };
    assert_eq!(z_message, "not many".to_string());
}
