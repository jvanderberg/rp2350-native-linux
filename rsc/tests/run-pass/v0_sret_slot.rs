//@ milestone: M2
// A call result returned through memory (an sret buffer) that nothing
// reads still needs a buffer of its own. Lowering v0 gave such a result
// no slot, so the callee wrote it at sp + 0: over the caller's saved sret
// pointer (f0 then returned through garbage) or over a recursion's. From
// the fuzzer (harness/fuzz/found/wrong-output-v0-sret-slot).
fn k() -> Option<Result<u16, i32>> {
    None
}
fn f0() -> Option<Result<u16, i32>> {
    let _v = k();
    Some(Ok(128))
}
fn f4(n: u32) -> Option<&'static str> {
    if n == 0 {
        return Some("base");
    }
    let _ = f4(n - 1);
    if n % 2 == 0 { Some("even") } else { None }
}
fn f5(a: u32, b: u32, c: u32, d: u32, e: u32) -> (u64, u64) {
    // a stack argument and an unread indirect result in one frame
    let _ = f5_inner(a, b, c, d, e);
    (a as u64 + e as u64, (b * c * d) as u64)
}
fn f5_inner(a: u32, b: u32, c: u32, d: u32, e: u32) -> (u64, u64) {
    (a as u64 * 1000, (b + c + d + e) as u64)
}
fn main() {
    println!("{:?}", f0());
    println!("{:?} {:?} {:?}", f4(0), f4(3), f4(4));
    println!("{:?}", f5(1, 2, 3, 4, 5));
}
