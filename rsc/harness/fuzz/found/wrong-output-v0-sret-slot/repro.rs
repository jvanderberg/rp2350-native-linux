// -Z regalloc=off (lowering v0): the incoming sret pointer is spilled to
// [sp, #0], and the same slot is the sret buffer of the call to k(): k's
// 12-byte result overwrites the pointer, so f0 writes its own result
// through garbage. rustc: Some(Ok(128)); rsc -Z regalloc=off: None. The
// default (LIR) path agrees.
fn k() -> Option<Result<u16, i32>> {
    None
}
fn f0() -> Option<Result<u16, i32>> {
    let _v = k();
    Some(Ok(128))
}
fn main() {
    println!("{:?}", f0());
}
