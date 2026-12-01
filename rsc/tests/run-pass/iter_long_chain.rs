//@ milestone: M6
// G181: 24 iterator adapters in one chain. Trait selection was 2^N in the
// chain's depth (each adapter's `I: Iterator<Item = A>` selected twice a
// level); a return to that times out the gate instead of passing slowly.
fn main() {
    let v: Vec<u32> = (0..100u32).map(|x| x + 1).filter(|x| *x > 2).map(|x| x * 3).skip(1).take(90).filter(|x| x % 5 != 0).map(|x| x ^ 7).step_by(1).map(|x| x + 1).filter(|x| *x > 2).map(|x| x * 3).skip(1).take(90).filter(|x| x % 5 != 0).map(|x| x ^ 7).step_by(1).map(|x| x + 1).filter(|x| *x > 2).map(|x| x * 3).skip(1).take(90).filter(|x| x % 5 != 0).map(|x| x ^ 7).step_by(1).collect();
    println!("{} {:?}", v.len(), v.iter().take(5).collect::<Vec<_>>());
    let n = (0..10u64).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).map(|x| x + 1).count();
    println!("{}", n);
}
