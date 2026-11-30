//@ rank: 2
//@ item: rem_euclid, div_euclid
//@ src: std
fn main() {
    println!("{} {}", (-7i32).rem_euclid(3), (-7i32) % 3);
    println!("{} {}", (-7i32).div_euclid(3), -7 / 3);
    println!("{}", 7i32.rem_euclid(-3));
    let idx = (0i32 - 1).rem_euclid(5) as usize;
    println!("{idx} {}", (-1.5f64).rem_euclid(1.0));
}
