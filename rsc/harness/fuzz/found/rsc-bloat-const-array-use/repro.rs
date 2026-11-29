//@ max-text: 800
// each use of a const array builds the whole array: `idx_const` is 352 bytes of
// code, `idx_static` 32; a fn with a dozen `C2[i]` uses of a [i32; 40] const was
// 8x its source (found/rsc-bloat-const-array-use/min.rs)
const C0: [u64; 40] = [7u64; 40];
static G0: [u64; 40] = [7u64; 40];
fn idx_const(i: usize) -> u64 {
    C0[i % 40] ^ C0[(i + 1) % 40] ^ C0[(i + 2) % 40] ^ C0[(i + 3) % 40]
}
fn idx_static(i: usize) -> u64 {
    G0[i % 40] ^ G0[(i + 1) % 40] ^ G0[(i + 2) % 40] ^ G0[(i + 3) % 40]
}
fn main() {
    println!("{} {}", idx_const(3), idx_static(4));
}
