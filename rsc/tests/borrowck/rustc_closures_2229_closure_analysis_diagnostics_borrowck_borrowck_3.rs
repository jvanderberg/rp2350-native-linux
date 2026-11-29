//@ milestone: M6
//@ expect: E0373
// From rustc's tests/ui/closures/2229_closure_analysis/diagnostics/borrowck/borrowck-3.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Debug)]
struct Point {
    x: String,
    y: String,
}
fn main() {
    let mut c = {
        let mut p = Point {x: "1".to_string(), y: "2".to_string() };
        || {
           let x = &mut p.x;
           println!("{:?}", p);
        }
    };
    c();
}
