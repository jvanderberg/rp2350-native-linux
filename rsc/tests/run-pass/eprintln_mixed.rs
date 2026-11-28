//@ milestone: M1
// stderr is not compared; stdout must still come out whole and in order.
fn main() {
    println!("out 1");
    eprintln!("err 1");
    println!("out 2");
    eprint!("err 2 ");
    eprintln!("{}", 3);
    println!("out {}", 3);
}
