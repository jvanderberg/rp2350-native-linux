// won't fix (M6): rsc counts columns in chars, rustc in display width.
// wrong-outcome (sema or codegen: the column of a panic's Location): rustc counts a wide
// character (East Asian Wide, '中') as two columns, as its diagnostics do, so the unwrap's
// panic is at 10:52 in rustc and 10:51 in rsc. A narrow non-ASCII char ('é', 2 bytes) and an
// escape ('\u{4e2d}') agree; "中中" before it moves rustc's column by 2.
#[inline(never)]
fn id<T>(x: T) -> T { x }
fn main() {
    let x: u32 = id(100_000);
    let r: u32 = { let _c = '中'; x.checked_mul(x).unwrap() };
    println!("{}", r);
}
