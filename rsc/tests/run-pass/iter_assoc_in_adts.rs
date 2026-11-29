//@ milestone: M6
// G6: core's FlatMap shape (`Option<U::IntoIter>`, `U: IntoIterator`), a
// derive on a struct with `I::Item`, an enum's variant, a Drop impl.
struct Fm<I, U: IntoIterator, F> {
    iter: I,
    f: F,
    front: Option<U::IntoIter>,
}

impl<I: Iterator, U: IntoIterator, F: FnMut(I::Item) -> U> Iterator for Fm<I, U, F> {
    type Item = U::Item;
    fn next(&mut self) -> Option<U::Item> {
        loop {
            if let Some(it) = &mut self.front {
                if let Some(x) = it.next() {
                    return Some(x);
                }
            }
            let y = self.iter.next()?;
            self.front = Some((self.f)(y).into_iter());
        }
    }
}

fn fm<I: Iterator, U: IntoIterator, F: FnMut(I::Item) -> U>(iter: I, f: F) -> Fm<I, U, F> {
    Fm { iter, f, front: None }
}

#[derive(Clone, Debug)]
struct Last<I: Iterator> {
    it: I,
    last: Option<I::Item>,
}

enum Step<I: Iterator> {
    More(I::Item),
    Done,
}

struct Loud<I: Iterator>(I, Option<I::Item>);

impl<I: Iterator> Drop for Loud<I> {
    fn drop(&mut self) {
        println!("drop loud {}", self.1.is_some());
    }
}

fn step<I: Iterator>(i: &mut I) -> Step<I> {
    match i.next() {
        Some(x) => Step::More(x),
        None => Step::Done,
    }
}

fn main() {
    let w = vec![1u32, 2, 3];
    let v: Vec<u32> = fm(w.iter(), |x| vec![*x; *x as usize]).collect();
    println!("{:?}", v);
    let l = Last { it: 0..3, last: Some(9) };
    let m = l.clone();
    println!("{:?} {:?}", l, m.last);
    let mut r = 5..7;
    let mut n = 0;
    while let Step::More(x) = step(&mut r) {
        n += x;
    }
    println!("{}", n);
    let _a = Loud(0..1, Some(3));
    let _b = Loud(w.iter(), None);
}
