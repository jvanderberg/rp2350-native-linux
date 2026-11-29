//@ milestone: M5
//@ expect: accept
// From rustc's tests/ui/match/issue-36401.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#[derive(Debug)]
pub enum Event {
    Key(u8),
    Resize,
    Unknown(u16),
}

static XTERM_SINGLE_BYTES : [(u8, Event); 1] = [(1,  Event::Resize)];

fn main() {
    match XTERM_SINGLE_BYTES[0] {
        (1, Event::Resize) => {},
        ref bad => panic!("unexpected {:?}", bad)
    }
}
