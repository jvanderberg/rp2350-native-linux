//@ milestone: M6
// G58: references in a `const` or `static`: a slice of literals, of `&str`, a
// lookup table of structs with a `&'static [&str]` field, `&T`, `&&T`, an
// empty slice; each the address of its own static data.
struct Op {
    name: &'static str,
    args: &'static [&'static str],
    code: u8,
}
const ONE: &[u8] = &[1, 2, 3];
const ROWS: &[&str] = &["x", "yy"];
const EMPTY: &[u32] = &[];
const N: &u32 = &7;
const NN: &&i16 = &&-3;
const PAIR: &(u8, &str) = &(4, "four");
static OPS: [Op; 3] = [
    Op { name: "add", args: &["a", "b"], code: 1 },
    Op { name: "neg", args: &["a"], code: 2 },
    Op { name: "nop", args: &[], code: 0 },
];
static TABLE: &[Op] = &[Op { name: "jmp", args: &["t"], code: 9 }];
fn main() {
    println!("{} {} {:?}", ONE.len(), ROWS[1], ONE);
    println!("{} {} {} {}", EMPTY.len(), N, NN, PAIR.1);
    let s: u32 = ONE.iter().map(|&x| x as u32).sum();
    println!("{}", s + *N);
    for op in OPS.iter() {
        println!("{} {} {:?}", op.name, op.code, op.args);
    }
    for op in TABLE {
        println!("{} {:?}", op.name, op.args);
    }
    let f = |i: usize| ROWS.get(i).copied();
    println!("{:?} {:?}", f(0), f(5));
}
