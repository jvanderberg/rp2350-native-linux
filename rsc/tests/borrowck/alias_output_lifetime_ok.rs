//@ milestone: M6
//@ expect: accept
// A type alias's arguments keep their lifetimes in a signature: with two
// input lifetimes, `io::Result<H<'a>>` names the output's.
use std::io;

struct H<'a> {
    r: &'a u32,
}

fn pick<'a, 'b>(a: &'a u32, b: &'b u32) -> io::Result<H<'a>> {
    let _ = b;
    Ok(H { r: a })
}

fn main() {
    let x = 1;
    let h;
    {
        let y = 2;
        h = pick(&x, &y).unwrap();
    }
    println!("{}", h.r);
}
