//@ milestone: M6
// A bound naming an earlier bound's associated type (`I: Iterator, F:
// FnMut(I::Item) -> U`), inline and in `where`; and G18's projections
// through IntoIterator, a direct impl's (Vec, `&[T]`) beside the blanket
// one's (a Range): flat_map's core signature as a free fn.
fn fm<I: Iterator, U: IntoIterator, F: FnMut(I::Item) -> U>(i: I, mut f: F) -> Vec<U::Item> {
    let mut out = Vec::new();
    for x in i {
        let mut it: U::IntoIter = f(x).into_iter();
        while let Some(y) = it.next() {
            out.push(y);
        }
    }
    out
}

fn count_if<I, F>(i: I, mut f: F) -> usize
where
    I: Iterator,
    F: FnMut(&I::Item) -> bool,
{
    let mut n = 0;
    for x in i {
        if f(&x) {
            n += 1;
        }
    }
    n
}

fn main() {
    let w: Vec<u64> = vec![1, 2, 3];
    println!("{:?}", fm(w.iter(), |y| vec![*y; *y as usize]));
    println!("{:?}", fm(w.iter(), |y| 0..*y));
    let v: Vec<String> = vec![String::from("ab")];
    println!("{:?}", fm(v.iter(), |s| s.clone().into_bytes()));
    println!("{:?}", fm(w.iter(), |y| &w[..*y as usize]));
    println!("{}", count_if(w.iter(), |y| **y > 1));
}
