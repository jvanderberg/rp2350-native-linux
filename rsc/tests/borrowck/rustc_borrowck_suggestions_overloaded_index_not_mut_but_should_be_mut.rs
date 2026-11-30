//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/suggestions/overloaded-index-not-mut-but-should-be-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let mut map = std::collections::BTreeMap::new();
    map.insert(0, "string".to_owned());

    let string = &map[&0];
    string.push_str("test");

    let mut map = std::collections::HashMap::new();
    map.insert(0, "string".to_owned());

    let string = &map[&0];
    string.push_str("test");

    let mut vec = vec![String::new(), String::new()];
    let string = &vec[0];
    string.push_str("test");
}
