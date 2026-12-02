//@ milestone: M6
//@ std-lite: oracle-only
// G252 (pulse-rs port): <[T]>::copy_within, the port's repro, overlap
// both ways, empty and full ranges, a subslice, then core's panic for a
// destination past the end (at the caller: track_caller).
// pulse-rs: a history buffer shifted left by one (C's memmove).
fn main() {
    let mut h = vec![1u32, 2, 3, 4, 5];
    h.copy_within(1.., 0);
    h[4] = 6;
    println!("{:?}", h);
    let mut a = [1, 2, 3, 4, 5];
    a.copy_within(0..2, 3);
    println!("{:?}", a);
    let mut b = [0u8, 1, 2, 3, 4, 5, 6, 7];
    b.copy_within(2..6, 3);
    println!("{:?}", b);
    b.copy_within(3..=6, 1);
    println!("{:?}", b);
    b.copy_within(4..4, 8);
    b.copy_within(.., 0);
    b[..4].copy_within(1..3, 0);
    println!("{:?}", b);
    let mut w = [1i64, -2, 3];
    w.copy_within(..2, 1);
    println!("{:?}", w);
    let mut e = [1, 2, 3];
    e.copy_within(1..3, 2);
}
