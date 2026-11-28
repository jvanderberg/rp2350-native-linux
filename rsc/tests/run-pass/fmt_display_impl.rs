//@ milestone: M2
// User `impl fmt::Display` and `impl fmt::Debug`: write!, writeln!, `?`,
// f.write_str, f.pad (which honors width, fill and alignment), and
// derive(Debug) of a type holding one with a manual Debug.
use std::fmt;

struct Point {
    x: i32,
    y: i32,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

enum Suit {
    Hearts,
    Spades,
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Suit::Hearts => "hearts",
            Suit::Spades => "spades",
        };
        f.pad(s)
    }
}

struct Secret(u32);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Secret(")?;
        write!(f, "{}", self.0 % 10)?;
        f.write_str("..)")
    }
}

#[derive(Debug)]
struct Holder {
    name: &'static str,
    secret: Secret,
}

struct Grid {
    rows: [[u8; 3]; 2],
}

impl std::fmt::Display for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for r in 0..2 {
            for c in 0..3 {
                if c > 0 {
                    write!(f, " ")?;
                }
                write!(f, "{:>2}", self.rows[r][c])?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

fn show(p: &Point) -> fmt::Result {
    println!("show {}", p);
    Ok(())
}

fn main() {
    let p = Point { x: 3, y: -4 };
    println!("{}", p);
    println!("[{}] [{:>8}] [{:<8}] [{:*^10}]", Suit::Hearts, Suit::Spades, Suit::Hearts, Suit::Spades);
    println!("{:?}", Secret(1234));
    let h = Holder { name: "h", secret: Secret(77) };
    println!("{:?}", h);
    println!("{:#?}", h);
    let g = Grid { rows: [[1, 2, 3], [40, 50, 60]] };
    print!("{}", g);
    let r = show(&p);
    println!("{:?} {}", r, is_ok_or_helper(&r));
    let e: fmt::Result = Err(fmt::Error);
    println!("{:?}", e);
}


fn is_ok_or_helper(r: &fmt::Result) -> bool {
    match r {
        Ok(()) => true,
        Err(_) => false,
    }
}
