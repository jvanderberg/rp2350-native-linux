//@ milestone: M3
//@ expect: E0621
// A struct parameter whose lifetime is elided, its field returned with a
// named lifetime.
struct Holder<'a> {
    r: &'a i32,
}

fn get<'b>(h: Holder<'_>) -> &'b i32 {
    h.r
}

fn main() {
    let a = 1;
    let h = Holder { r: &a };
    println!("{}", get(h));
}
