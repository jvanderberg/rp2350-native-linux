//@ milestone: M4
// Range facts (codegen's check elimination) must keep this check: an index a call changes after its test: the check stays.
fn bump(x: &mut usize) {
    *x += 4;
}

fn main() {
    let a = [1, 2, 3, 4];
    let mut i = 0;
    while i < a.len() {
        println!("{}", a[i]);
        bump(&mut i);
        println!("{}", a[i]);
    }
}
