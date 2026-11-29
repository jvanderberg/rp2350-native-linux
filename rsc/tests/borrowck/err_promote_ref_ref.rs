//@ milestone: M5
//@ expect: E0716
// No promotion through a borrow of a non-constant or a `&mut`: the
// temporaries die at the end of their statement.

fn main() {
    let r: &&mut i32;
    {
        r = &&mut 0;
    }
    let _ = **r;
    let x = 1;
    let s: &&i32;
    {
        s = &&(x + 1);
    }
    let _ = **s;
}
