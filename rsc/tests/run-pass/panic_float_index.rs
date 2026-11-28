//@ milestone: M2
fn idx(xs: &[f64], f: f64) -> f64 {
    xs[f as usize]
}

fn main() {
    let xs = [1.5, 2.5, 3.5];
    println!("{}", idx(&xs, 0.9));
    println!("{}", idx(&xs, -5.0));
    println!("{}", idx(&xs, 2.99));
    println!("{}", idx(&xs, 1e30));
}
