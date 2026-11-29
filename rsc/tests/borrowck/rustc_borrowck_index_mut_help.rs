//@ milestone: M5
//@ expect: E0594,E0596
// From rustc's tests/ui/borrowck/index-mut-help.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// When mutably indexing a type that implements `Index` but not `IndexMut`, a
// special 'help' message is added to the output.
use std::collections::HashMap;


fn main() {
    let mut map = HashMap::new();
    map.insert("peter", "23".to_string());

    map["peter"].clear();
    map["peter"] = "0".to_string();
    let _ = &mut map["peter"];
}
