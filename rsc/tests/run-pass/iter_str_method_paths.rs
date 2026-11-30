//@ milestone: M6
// G93: `str::len`, `str::is_empty`, `str::as_bytes` (compiler-known) and
// prelude-trait methods (`str::trim`) as fn values and paths.
fn main() {
    let w = ["ab ", "", " cde"];
    let a: Vec<usize> = w.iter().map(|s| *s).map(str::len).collect();
    let b: Vec<bool> = w.iter().copied().map(str::is_empty).collect();
    let c: Vec<&str> = w.iter().copied().map(str::trim).collect();
    let d: Vec<&[u8]> = w.iter().copied().map(str::as_bytes).collect();
    println!("{:?} {:?} {:?} {:?}", a, b, c, d);
    println!("{} {} {}", str::len("hello"), <str>::is_empty("x"), str::trim("  y "));
    let f: fn(&str) -> usize = str::len;
    println!("{}", f("four"));
}
