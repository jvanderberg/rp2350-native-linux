//@ milestone: M6
//@ expect: E0515
// B-hunt: `?` converting an error that borrows a local into a 'static one (G134)
#[derive(Debug)]
enum PErr<'a> { Bad(&'a str) }
fn check(s: &str) -> Result<(), PErr<'_>> { Err(PErr::Bad(s)) }
fn run() -> Result<(), PErr<'static>> {
    let s = String::from("k");
    check(&s)?;
    Ok(())
}
fn main() { let _ = run(); }
