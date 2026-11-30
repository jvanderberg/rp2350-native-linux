//@ milestone: M5
//@ expect: E0596
// From rustc's tests/ui/borrowck/issue-115259-suggest-iter-mut.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
#![allow(unused_mut)]
#![allow(dead_code)]

pub trait Layer {
    fn process(&mut self) -> u32;
}

pub struct State {
    layers: Vec<Box<dyn Layer>>,
}

impl State {
    pub fn process(&mut self) -> u32 {
        self.layers.iter().fold(0, |result, mut layer| result + layer.process())
    }
}

fn main() {}
