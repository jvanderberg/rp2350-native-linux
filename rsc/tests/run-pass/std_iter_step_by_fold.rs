//@ milestone: M6
//@ std-lite: oracle-only
// G99: StepBy's fold and try_fold are core's (the first item by `next`,
// not `nth(0)`), so a `take(0).rev()` under it isn't drained from the
// back; and each consumer pulls through the adapters as core's do.
fn main() {
    let w = vec![1, 2, 3, 4, 5];
    let c = w.iter().map(|x| { println!("fx {}", x); x }).take(0).rev().step_by(2).count();
    println!("r {}", c);
    let c = w.iter().map(|x| { println!("fy {}", x); x }).take(2).rev().step_by(2).count();
    println!("r {}", c);
    let mut it = w.iter().map(|x| { println!("fz {}", x); *x }).take(3).rev().step_by(2);
    println!("{:?}", it.find(|x| *x < 3));
    let s: i32 = w.iter().take(4).rev().step_by(3).copied().filter(|x| { println!("p {}", x); x % 2 == 0 }).sum();
    println!("s {}", s);
    let v: Vec<i32> = w.iter().chain(w.iter().take(0).rev()).step_by(2).copied().collect();
    println!("{:?}", v);
    println!("{:?}", w.iter().rev().step_by(2).position(|x| *x == 1));
    println!("{:?}", w.iter().step_by(2).rev().map(|x| { println!("b {}", x); x }).last());
}
