//@ rank: 4
//@ item: a recursive macro (max!(a, b, c))
//@ src: RBE 17.1.3
macro_rules! max {
    ($x:expr) => { $x };
    ($x:expr, $($rest:expr),+) => {{
        let a = $x;
        let b = max!($($rest),+);
        if a > b { a } else { b }
    }};
}
fn main() {
    println!("{} {} {}", max!(3), max!(1, 9, 4), max!(2, 8, 5, 11, 0));
}
