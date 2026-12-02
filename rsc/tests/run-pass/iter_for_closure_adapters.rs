//@ milestone: M6
// G26b (Z): a `for` over an adapter that holds a closure, whose
// signature typeck knows before the closure's body has its IR.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3, 4, 5];
    let mut s = String::new();
    for x in w.iter().map(|y: &u64| *y + 1) {
        s.push_str(&format!("{} ", x));
    }
    println!("{}", s);
    let mut t = 0;
    for x in w.iter().filter(|y| **y % 2 == 1) {
        t += x;
    }
    println!("{}", t);
    for x in w.iter().filter_map(|y| if *y > 3 { Some(y * 10) } else { None }) {
        println!("fm {}", x);
    }
    for x in w.iter().skip_while(|y| **y < 4) {
        println!("sw {}", x);
    }
    for x in w.iter().flat_map(|y| vec![*y; *y as usize % 3].into_iter()) {
        print!("{} ", x);
    }
    println!();
    for (i, x) in w.iter().map(|y| y * y).enumerate() {
        print!("{}:{} ", i, x);
    }
    println!();
    for x in w.iter().filter(|y| **y > 3).chain(w.iter().take(1)) {
        print!("{} ", x);
    }
    println!();
    let k = 2;
    let mut n = 0;
    for x in w.iter().map(move |y| y * k).filter(|y| *y > 4) {
        n += x;
    }
    println!("{}", n);
}
