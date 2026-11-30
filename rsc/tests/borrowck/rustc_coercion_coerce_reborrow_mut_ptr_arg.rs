//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-reborrow-mut-ptr-arg.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct SpeechMaker {
    speeches: usize
}

fn talk(x: &mut SpeechMaker) {
    x.speeches += 1;
}

fn give_a_few_speeches(speaker: &mut SpeechMaker) {

    // Here speaker is reborrowed for each call, so we don't get errors
    // about speaker being moved.

    talk(speaker);
    talk(speaker);
    talk(speaker);
}

pub fn main() {
    let mut lincoln = SpeechMaker {speeches: 22};
    give_a_few_speeches(&mut lincoln);
}
