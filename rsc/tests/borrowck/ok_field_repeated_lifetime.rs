//@ milestone: M5
//@ expect: accept
// Fields naming one lifetime twice, used as rustc allows: the same
// lifetime, a longer one by a bound, reads through the field, and a
// `&'a mut &'a` written with a value that lives as long.

enum Ast<'a> {
    Num(usize),
    Add(&'a Ast<'a>, &'a Ast<'a>),
}

fn same<'a>(x: &'a Ast<'a>, y: &'a Ast<'a>) -> Ast<'a> {
    Ast::Add(x, y)
}

fn longer<'a, 'b: 'a>(x: &'a Ast<'a>, y: &'b Ast<'b>) -> Ast<'a> {
    Ast::Add(x, y)
}

struct T<'a> {
    r: &'a T<'a>,
    n: i32,
}

fn get<'a>(t: &T<'a>) -> &'a T<'a> {
    t.r
}

struct M<'a> {
    r: &'a mut &'a i32,
}

fn set<'a>(m: M<'a>, x: &'a i32) {
    *m.r = x;
}

fn read<'a>(m: M<'a>) -> &'a i32 {
    *m.r
}

struct S<'a> {
    v: &'a [&'a str],
    o: Option<&'a S<'a>>,
}

fn first<'a>(s: &S<'a>) -> &'a str {
    s.v[0]
}

fn main() {
    let w = ["x"];
    let s = S { v: &w, o: None };
    let t = S { v: &w, o: Some(&s) };
    let _ = first(&t);
    let mut a = &1;
    let b = 2;
    {
        let m = M { r: &mut a };
        *m.r = &b;
    }
    let _ = a;
    let _ = (same, longer, get, set, read, Ast::Num(0));
}
