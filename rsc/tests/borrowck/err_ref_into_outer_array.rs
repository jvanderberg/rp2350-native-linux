//@ milestone: M3
//@ expect: E0597
// Storing a reference to a block-local into an outer array.
fn main() {
    let mut refs = [&0, &0];
    {
        let x = 5;
        refs[1] = &x;
    }
    println!("{}", refs[1]);
}
