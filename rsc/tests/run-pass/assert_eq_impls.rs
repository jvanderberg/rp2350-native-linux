//@ milestone: M5
// assert_eq!/assert_ne! compare through PartialEq like `==`: a user impl,
// another type on the right (`impl PartialEq<&str> for Name`), temporaries;
// the failure prints each side with its own Debug.
#[derive(Debug)]
struct Name(&'static str);
impl PartialEq for Name {
    fn eq(&self, o: &Name) -> bool {
        self.0 == o.0
    }
}
impl PartialEq<&str> for Name {
    fn eq(&self, o: &&str) -> bool {
        self.0 == *o
    }
}
#[derive(Debug, PartialEq, Clone)]
struct W<T> {
    v: T,
}
fn main() {
    let a = Name("a");
    assert_eq!(a, "a");
    assert_ne!(a, "b");
    let b = Name("a");
    assert_eq!(a, b);
    assert_eq!(a, Name("a"));
    let w = W { v: 3u8 };
    assert_eq!(w, W { v: 3 });
    assert_eq!(w.clone(), w);
    assert_ne!(w, W { v: 4 }, "w is {:?}", w);
    println!("{:?} {:?} {:?}", a, b, w);
    assert_eq!(a, "z");
}
