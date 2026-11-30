//@ rank: 1
//@ item: if as an expression in let
//@ src: Book 3.5
fn main() {
    let condition = true;
    let number = if condition { 5 } else { 6 };
    let label = if number > 5 { "big" } else { "small" };
    println!("{number} {label}");
    let abs = |x: i32| if x < 0 { -x } else { x };
    println!("{}", abs(-4));
}
