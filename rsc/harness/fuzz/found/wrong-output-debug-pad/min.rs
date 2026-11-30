use std::fmt;

struct Dp(&'static str);

impl fmt::Debug for Dp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(self.0)
    }
}

fn main() {
    println!("[{:?}] [{:6?}] [{:>6?}] [{:.1?}] {:?}", Dp("dbg"), Dp("dbg"), Dp("dbg"), Dp("dbg"), vec![Dp("a"), Dp("bc")]);
}
