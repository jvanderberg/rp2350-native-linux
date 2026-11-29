//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: an index written through a reference after its test: the check stays.
fn main() {
    let a = [1, 2, 3, 4];
    let mut i = 1;
    let p = &mut i;
    let n = a.len();
    if *p < n {
        println!("{}", a[*p]);
    }
    if i < n {
        let q = &mut i;
        *q = 9;
        println!("{}", a[i]);
    }
}
