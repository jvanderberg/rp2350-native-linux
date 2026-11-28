//@ milestone: M3
//@ expect: accept
// A reference taken out of a struct's field lives on after the struct is
// gone (its lifetime is the borrowed local's, not the struct's).
struct Pair<'a> {
    first: &'a i32,
    second: &'a i32,
}

fn pick<'a>(p: Pair<'a>, big: bool) -> &'a i32 {
    if big {
        p.second
    } else {
        p.first
    }
}

fn main() {
    let a = 1;
    let b = 2;
    let r;
    {
        let p = Pair { first: &a, second: &b };
        r = pick(p, true);
    }
    println!("{}", r);
}
