//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: a bound that changes in the loop is no bound.
fn f(a: &[u32]) {
    let mut n = a.len();
    let mut i = 0;
    while i < n {
        if i == 1 {
            n += 3;
        }
        println!("{}", a[i]);
        i += 1;
    }
}

fn main() {
    f(&[5, 6, 7]);
}
