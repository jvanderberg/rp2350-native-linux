//@ milestone: M6
// G89: an expected `&[&[T]]` reaches the array literal's elements, each
// inner `&[_; N]` unsized (rustc's check_expr_array coercion target).
fn total(rows: &[&[i64]]) -> i64 {
    let mut s = 0;
    for r in rows {
        for &x in r.iter() { s += x; }
    }
    s
}
fn widths(rows: &[&[u8]]) -> Vec<usize> { rows.iter().map(|r| r.len()).collect() }
struct Grid<'a> { rows: &'a [&'a [char]] }
fn main() {
    println!("{}", total(&[&[1, 1], &[1, 0]]));
    println!("{}", total(&[&[5], &[], &[2, 3, 4]]));
    let s: &[&[u8]] = &[b"ab", b"c"];
    println!("{:?} {:?}", s, widths(s));
    let g = Grid { rows: &[&['a', 'b'], &['c']] };
    println!("{} {}", g.rows.len(), g.rows[0][1]);
    let names: &[&str] = &["x", "yz"];
    let nested: &[&[&str]] = &[names, &["w"]];
    println!("{:?}", nested);
}
