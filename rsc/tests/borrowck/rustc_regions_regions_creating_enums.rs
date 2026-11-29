//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/regions/regions-creating-enums.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
enum Ast<'a> {
    Num(usize),
    Add(&'a Ast<'a>, &'a Ast<'a>)
}

fn build() {
    let x = Ast::Num(3);
    let y = Ast::Num(4);
    let z = Ast::Add(&x, &y);
    compute(&z);
}

fn compute(x: &Ast) -> usize {
    match *x {
      Ast::Num(x) => { x }
      Ast::Add(x, y) => { compute(x) + compute(y) }
    }
}

fn map_nums<'a,'b, F>(x: &Ast, f: &mut F) -> &'a Ast<'b> where F: FnMut(usize) -> usize {
    match *x {
      Ast::Num(x) => {
        return &Ast::Num((*f)(x));
      }
      Ast::Add(x, y) => {
        let m_x = map_nums(x, f);
        let m_y = map_nums(y, f);
        return &Ast::Add(m_x, m_y);
      }
    }
}

fn main() {}
