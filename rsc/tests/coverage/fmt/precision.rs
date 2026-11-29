//@ rank: 1
//@ item: {:.2} on floats
//@ src: RBE 1.2
fn main() {
    let x = 3.14159265;
    println!("{:.0} {:.1} {:.2} {:.5}", x, x, x, x);
    println!("{:.2}", 2.675);
    println!("{:.3}", 1.0f32 / 3.0);
    println!("{:.2}", -0.004);
    println!("{:.1}", 0.05);
}
