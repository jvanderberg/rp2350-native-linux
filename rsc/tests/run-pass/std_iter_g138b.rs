//@ milestone: M6
//@ std-lite: 32-bit-only
// G138, part 2: cycle, scan, map_while, iter::successors,
// iter::repeat_with: items, size_hint, closure call order, capacities,
// and the edges: a cycle of an empty iterator, Scan/MapWhile unfused.
fn main() {
    let e: Vec<i32> = Vec::new();
    let cy: Vec<i32> = [1, 2, 3].iter().cycle().take(7).cloned().collect();
    println!("{:?}", cy);
    let mut ec = e.iter().cycle();
    println!("{:?} {:?} {:?}", ec.next(), ec.next(), ec.size_hint());
    let ci = [1, 2].iter().cycle();
    println!("{:?}", ci.size_hint());
    let run: Vec<i32> = [1, 2, 3, 4].iter().scan(0, |acc, &x| {
        *acc += x;
        Some(*acc)
    }).collect();
    println!("{:?}", run);
    let mut sc = [1, 2, 3, 4].iter().scan(0, |acc, &x| {
        *acc += 1;
        if x == 2 { None } else { Some(x * 10 + *acc) }
    });
    println!("{:?} {:?} {:?} {:?} {:?}", sc.next(), sc.next(), sc.next(), sc.size_hint(), sc.next());
    let mw: Vec<i32> = ["1", "2", "x", "4"].iter().map_while(|s| s.parse().ok()).collect();
    println!("{:?}", mw);
    let mut mw2 = ["1", "x", "3"].iter().map_while(|s| s.parse::<i32>().ok());
    println!("{:?} {:?} {:?} {:?}", mw2.size_hint(), mw2.next(), mw2.next(), mw2.next());
    let su: Vec<u32> = std::iter::successors(Some(1u32), |x| if *x < 100 { Some(x * 3) } else { None }).collect();
    println!("{:?}", su);
    let mut s0 = std::iter::successors(None::<u8>, |_| Some(1));
    println!("{:?} {:?}", s0.size_hint(), s0.next());
    let mut s1 = std::iter::successors(Some(5u8), |&x| x.checked_sub(2));
    println!("{:?} {:?} {:?}", s1.size_hint(), s1.next(), s1.size_hint());
    let rw: Vec<String> = std::iter::repeat_with(|| "x".to_string()).take(2).collect();
    println!("{:?} {}", rw, rw.capacity());
    let mut k = 1;
    let pw: Vec<i32> = std::iter::repeat_with(|| { k *= 2; k }).take(5).collect();
    println!("{:?} {:?}", pw, std::iter::repeat_with(|| 0).size_hint());
}
