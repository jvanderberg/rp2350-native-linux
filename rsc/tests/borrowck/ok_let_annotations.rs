//@ milestone: M3
//@ expect: accept
// Annotations the values satisfy: string literals and promoted constants
// are 'static; a parameter keeps its own lifetime.
fn same<'a>(x: &'a i32) -> &'a i32 {
    let y: &'a i32 = x;
    y
}

fn main() {
    let s: &'static str = "hi";
    let c: &'static i32 = &5;
    let v = 7;
    let r: &i32 = same(&v);
    println!("{} {} {}", s, c, r);
}
