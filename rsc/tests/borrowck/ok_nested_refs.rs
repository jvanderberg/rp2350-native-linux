//@ milestone: M3
//@ expect: accept
// References to references, with an implied bound.
fn get<'a, 'b>(r: &'a &'b i32) -> &'b i32 {
    *r
}

fn main() {
    let x = 7;
    let rx = &x;
    let out;
    {
        let rrx = &rx;
        out = get(rrx);
    }
    println!("{}", out);
}
