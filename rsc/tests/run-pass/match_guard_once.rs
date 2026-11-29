//@ milestone: M5
// A guard is lowered once, not once per literal case of the arms after it
// (fuzz rsc-bloat-match-guard-dup): the rows from the first that doesn't
// test the switch's place are compiled where the earlier ones fail. Which
// arm runs, and whether a guard runs, must not change.
fn g(a: [u64; 4], n: &mut u32) -> bool { *n += 1; a > [9, 9, 9, 9] }
fn late(x: i8, a: [u64; 4], n: &mut u32) -> u64 {
    match x {
        1 => 1,
        p if g(a, n) => p as u64,
        9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 => 4,
        _ => 3,
    }
}
enum E { A(u8), B, C }
fn en(e: &E, k: u8, n: &mut u32) -> u8 {
    match e {
        E::A(0) => 10,
        x if { *n += 1; k > 2 } => match x { E::A(v) => *v, E::B => 20, E::C => 30 },
        E::A(v) if *v > 5 => 40,
        E::B | E::C => 50,
        _ => 60,
    }
}
fn opt(o: Option<i32>) -> i32 {
    if let Some(1) | Some(2) = o { return 12; }
    match o {
        Some(0) => 0,
        v if v.is_none() => -1,
        Some(3..=9) => 3,
        Some(x) => x,
        None => -2,
    }
}
fn main() {
    let mut n = 0;
    let big = [10, 0, 0, 0];
    let small = [1, 2, 3, 4];
    let xs = [1i8, 5, 9, 12, 16, 17, -3];
    let mut i = 0;
    while i < xs.len() {
        print!("{} {} ", late(xs[i], big, &mut n), late(xs[i], small, &mut n));
        i += 1;
    }
    println!("| guards {}", n);
    let mut m = 0;
    let es = [(E::A(0), 9), (E::A(7), 1), (E::A(3), 1), (E::B, 1), (E::C, 5), (E::A(4), 3)];
    let mut i = 0;
    while i < es.len() {
        print!("{} ", en(&es[i].0, es[i].1, &mut m));
        i += 1;
    }
    println!("| guards {}", m);
    let os = [Some(1), Some(0), None, Some(5), Some(42), Some(2)];
    let mut i = 0;
    while i < os.len() {
        print!("{} ", opt(os[i]));
        i += 1;
    }
    println!();
}
