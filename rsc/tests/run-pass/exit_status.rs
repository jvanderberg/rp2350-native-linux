//@ milestone: M2
// std::process::exit: status class "other"; stdout written before it stays.
fn main() {
    println!("before exit");
    std::process::exit(3);
}
