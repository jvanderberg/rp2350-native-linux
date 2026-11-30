//@ milestone: M6
// G147: Formatter::pad is Display whatever the spec (inside a Debug impl
// too), and a str's or char's Display::fmt / Debug::fmt called through an
// outer formatter is the trait asked for, not the spec's type.
use std::fmt;

struct D;
impl fmt::Debug for D {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad("abcdef")
    }
}
impl fmt::Display for D {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad("abcdef")
    }
}

struct W;
impl fmt::Debug for W {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("xyz")
    }
}

// Display of a str and a char from inside Debug
struct DS;
impl fmt::Debug for DS {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt("hi", f)?;
        fmt::Display::fmt(&'c', f)
    }
}

// Debug of a str and a char from inside Display
struct SD;
impl fmt::Display for SD {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt("hi", f)?;
        fmt::Debug::fmt(&'c', f)
    }
}

// a char padded through Display from inside Debug
struct C(char);
impl fmt::Debug for C {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

fn main() {
    println!("[{:?}] [{:>8?}] [{:.2?}] [{:>8.2?}]", D, D, D, D);
    println!("[{}] [{:>8}] [{:.2}] [{:>8.2}]", D, D, D, D);
    println!("[{:?}] [{:?}]", W, vec![D, D]);
    println!("[{:?}] [{}]", DS, SD);
    println!("[{:?}] [{:>4?}] [{:<3?}]", C('x'), C('y'), C('\n'));
    println!("[{:?}] [{:?}]", "plain", 'q');
    let v: Vec<&str> = vec!["a", "b"];
    println!("{:?} {:?}", v, Some("s"));
    let s = format!("{:>6?}|{:<6}|{:^7.3}", D, D, D);
    println!("{}", s);
}
