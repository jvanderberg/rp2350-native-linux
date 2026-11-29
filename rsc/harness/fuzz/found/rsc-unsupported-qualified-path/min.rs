struct S0 {
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
    }
}
static G0: u64 = 12_587_755_873_902_492_358;
fn f3(mut a0: Result<Result<u32, i32>, i32>, mut a1: i8, a2: i64) -> Option<S0> {
    let v1: i32 = pick((a2 < a2), pick(false, 46i32, -699852665i32), pick((G0 < G0), 59i32, <i32 as Make>::make(85831)));
    None
}
fn main() {
}
