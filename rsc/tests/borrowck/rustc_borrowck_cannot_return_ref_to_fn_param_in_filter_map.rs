//@ milestone: M5
//@ expect: E0515
// From rustc's tests/ui/borrowck/cannot-return-ref-to-fn-param-in-filter-map.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
//! Regression test for https://github.com/rust-lang/rust/issues/26619
pub struct History<'a> { pub _s: &'a str }

impl<'a> History<'a> {
    pub fn get_page(&self) {
        for s in vec!["1|2".to_string()].into_iter().filter_map(|ref line| self.make_entry(line)) {
            println!("{:?}", s);
        }
    }

    fn make_entry(&self, s: &'a String) -> Option<&str> {
        let parts: Vec<_> = s.split('|').collect();
        println!("{:?} -> {:?}", s, parts);

        if let [commit, ..] = &parts[..] { Some(commit) } else { None }
    }
}

fn main() {
    let h = History{ _s: "" };
    h.get_page();
}
