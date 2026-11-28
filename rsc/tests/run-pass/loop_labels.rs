//@ milestone: M1
fn main() {
    let mut pairs = 0;
    let mut i = 0;
    'outer: while i < 10 {
        i += 1;
        let mut j = 0;
        while j < 10 {
            j += 1;
            if j > i {
                continue 'outer;
            }
            if i * j > 30 {
                break 'outer;
            }
            pairs += 1;
        }
    }
    println!("pairs = {}, i = {}", pairs, i);
    let mut a = 0;
    let v = 'search: loop {
        a += 1;
        let mut b = 0;
        loop {
            b += 1;
            if a * b == 42 && b > a {
                break 'search a * 100 + b;
            }
            if b > 50 {
                break;
            }
        }
    };
    println!("v = {}", v);
}
