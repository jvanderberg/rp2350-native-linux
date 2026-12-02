//@ rank: 3
//@ item: $($x:expr),* repetition (a vec!-like macro)
//@ src: Book 19.5
//@ by-design: macro_rules (out of scope; decided 2026-11-29)
macro_rules! my_vec {
    ( $( $x:expr ),* $(,)? ) => {
        {
            let mut temp_vec = Vec::new();
            $( temp_vec.push($x); )*
            temp_vec
        }
    };
}
macro_rules! sum {
    ($($x:expr),+) => { 0 $(+ $x)+ };
}
fn main() {
    let v: Vec<i32> = my_vec![1, 2, 3,];
    println!("{:?} {}", v, sum!(1, 2, 3, 4));
}
