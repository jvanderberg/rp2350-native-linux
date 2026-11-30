//@ milestone: M6
// F0: char methods that read std's Unicode tables (non-ASCII input): the
// tables come once, from libstd.a's members, not from the program's
// object.
fn main() {
    let cs = ['A', 'z', 'É', 'ß', 'Ω', 'ж', '7', '٣', '中', ' '];
    for c in cs {
        println!("{} {} {} {} {}", c, c.is_alphabetic(), c.is_uppercase(), c.is_lowercase(), c.is_numeric());
    }
}
