//@ milestone: M6
//@ expect: accept
// From rustc's tests/ui/coercion/coerce-reborrow-mut-ptr-rcvr.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct SpeechMaker {
    speeches: usize
}

impl SpeechMaker {
    pub fn talk(&mut self) {
        self.speeches += 1;
    }
}

fn give_a_few_speeches(speaker: &mut SpeechMaker) {

    // Here speaker is reborrowed for each call, so we don't get errors
    // about speaker being moved.

    speaker.talk();
    speaker.talk();
    speaker.talk();
}

pub fn main() {
    let mut lincoln = SpeechMaker {speeches: 22};
    give_a_few_speeches(&mut lincoln);
}
