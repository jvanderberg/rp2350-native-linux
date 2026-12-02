//@ milestone: M5
//@ expect: E0594,E0596
// From rustc's tests/ui/borrowck/issue-85765-closure.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
fn main() {
    let _ = || {
        let mut test = Vec::new();
        let rofl: &Vec<Vec<i32>> = &mut test;
        rofl.push(Vec::new());

        let mut mutvar = 42;
        let r = &mutvar;
        *r = 0;

        #[rustfmt::skip]
        let x: &usize = &mut{0};
        *x = 1;

        #[rustfmt::skip]
        let y: &usize = &mut(0);
        *y = 1;
    };
}
