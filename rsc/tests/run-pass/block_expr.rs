//@ milestone: M1
fn unit() {}

fn main() {
    let a = {
        let b = 3;
        let c = 4;
        b * b + c * c
    };
    println!("{}", a);
    let d = {
        let mut t = 0;
        let mut i = 0;
        while i < 4 {
            t += i;
            i += 1;
        }
        t
    } + 100;
    println!("{}", d);
    let u = unit();
    let _ = u;
    let e = if a > 20 { { 1 } } else { 2 };
    println!("{}", e);
}
