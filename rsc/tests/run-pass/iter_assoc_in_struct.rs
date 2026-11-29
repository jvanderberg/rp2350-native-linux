//@ milestone: M6
// G6: an associated type of a struct's parameter in its fields (core's
// Peekable shape), through impls, a generic fn's `&mut Pk<I>`, a written
// `Pk<vec::IntoIter<String>>` (drops), and inference at a Range.
struct Pk<I: Iterator> {
    it: I,
    peeked: Option<Option<I::Item>>,
}

impl<I: Iterator> Pk<I> {
    fn new(it: I) -> Pk<I> {
        Pk { it, peeked: None }
    }
    fn peek(&mut self) -> Option<&I::Item> {
        if self.peeked.is_none() {
            self.peeked = Some(self.it.next());
        }
        match &self.peeked {
            Some(Some(x)) => Some(x),
            _ => None,
        }
    }
}

impl<I: Iterator> Iterator for Pk<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        match self.peeked.take() {
            Some(v) => v,
            None => self.it.next(),
        }
    }
}

fn first_two<I: Iterator>(p: &mut Pk<I>) -> (Option<I::Item>, Option<I::Item>) {
    (p.next(), p.next())
}

fn main() {
    let v = vec![1, 2, 3, 4];
    let mut p = Pk::new(v.iter());
    println!("{:?}", p.peek());
    println!("{:?}", p.next());
    let q: Pk<std::vec::IntoIter<String>> = Pk::new(vec![String::from("a"), String::from("b")].into_iter());
    let all: Vec<String> = q.collect();
    println!("{:?}", all);
    let mut r = Pk::new(0..5u8);
    println!("{:?} {:?}", first_two(&mut r), r.peek());
}
