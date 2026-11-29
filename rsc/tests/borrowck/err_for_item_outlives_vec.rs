//@ milestone: M6
//@ expect: E0597
// An item reference outliving the Vec its `for` borrowed.

fn main() {
    let r;
    {
        let v = vec![1, 2, 3];
        let mut last = &0;
        for x in &v {
            last = x;
        }
        r = last;
    }
    println!("{}", r);
}
