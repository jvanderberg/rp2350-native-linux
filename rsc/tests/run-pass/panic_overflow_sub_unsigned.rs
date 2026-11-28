//@ milestone: M2
fn countdown(mut n: u32) {
    loop {
        println!("{}", n);
        n -= 1;
    }
}

fn main() {
    countdown(3);
}
