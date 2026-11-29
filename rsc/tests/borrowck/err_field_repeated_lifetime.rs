//@ milestone: M5
//@ expect: reject
// A field whose type names one lifetime twice (`&'a T<'a>`, `&'a mut &'a
// i32`): its slots aren't one run of the ADT's, and the relations through
// it still hold (a recursive enum built from a shorter-lived part).

enum Ast<'a> {
    Num(usize),
    Add(&'a Ast<'a>, &'a Ast<'a>),
}

fn mk_add<'a, 'b>(x: &'a Ast<'a>, y: &'b Ast<'b>) -> Ast<'a> {
    Ast::Add(x, y)
}

struct T<'a> {
    r: &'a T<'a>,
    n: i32,
}

fn mk_t<'a, 'b>(y: &'b T<'b>) -> T<'a> {
    T { r: y, n: 0 }
}

fn main() {
    let _ = (mk_add, mk_t, Ast::Num(0));
}
