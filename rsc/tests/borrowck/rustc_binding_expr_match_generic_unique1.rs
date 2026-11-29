//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/binding/expr-match-generic-unique1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn test_generic<T: Clone, F>(expected: Box<T>, eq: F) where F: FnOnce(Box<T>, Box<T>) -> bool {
    let actual: Box<T> = match true {
        true => { expected.clone() },
        _ => panic!("wat")
    };
    assert!(eq(expected, actual));
}

fn test_box() {
    fn compare_box(b1: Box<bool>, b2: Box<bool>) -> bool {
        return *b1 == *b2;
    }
    test_generic::<bool, _>(Box::new(true), compare_box);
}

pub fn main() { test_box(); }
