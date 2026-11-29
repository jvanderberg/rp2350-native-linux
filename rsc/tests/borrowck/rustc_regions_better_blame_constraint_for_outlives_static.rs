//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/regions/better-blame-constraint-for-outlives-static.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! diagnostic test for #132749: ensure we pick a decent span and reason to blame for region errors
//! when failing to prove a region outlives 'static

struct Bytes(&'static [u8]);

fn deserialize_simple_string(buf: &[u8]) -> (Bytes, &[u8]) {
    let (s, rest) = buf.split_at(2);
    (Bytes(s), rest)
}

fn main() {}
