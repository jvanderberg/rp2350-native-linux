//@ milestone: M5
//@ expect: accept
// Constant promotion through a chain of shared borrows: `&&0` and
// `&(&0, 1)` are promoted whole, so they outlive the block they're made in.

fn main() {
    let r: &&i32;
    {
        r = &&0;
    }
    let s: &(&i32, i32);
    {
        s = &(&0, 1);
    }
    let t: &&[i32; 2];
    {
        t = &&[1, 2];
    }
    let _ = **r + *s.0 + t[0];
}
