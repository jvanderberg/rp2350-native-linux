//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/closures/closure_no_cap_coerce_many_unsafe_1.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
// Ensure we get correct unsafe function after coercion
unsafe fn add(a: i32, b: i32) -> i32 {
    a + b
}
fn main() {
    // We can coerce non-capturing closure to unsafe function
    let foo = match "+" {
        "+" => add,
        "-" => |a, b| (a - b) as i32,
        _ => unimplemented!(),
    };
    assert_eq!(unsafe { foo(5, 5) }, 10);


    // We can coerce unsafe function to non-capturing closure
    let foo = match "-" {
        "-" => |a, b| (a - b) as i32,
        "+" => add,
        _ => unimplemented!(),
    };
    assert_eq!(unsafe { foo(5, 5) }, 0);
}
