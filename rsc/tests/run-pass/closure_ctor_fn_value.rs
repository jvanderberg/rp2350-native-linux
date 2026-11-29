//@ milestone: M6
// G48: a tuple struct's or variant's constructor as a fn value (`.map(Some)`,
// `V::I`, `W`), in a generic body too, and as a `fn` pointer.
#[derive(Debug)] enum V { I(i32), P(i32, char), N }
#[derive(Debug)] struct W(i32);
#[derive(Debug)] struct G<T>(T, u8);
#[derive(Debug)] struct Sw(&'static str);
fn wrap<T>(v: Vec<T>) -> Vec<Option<T>> { v.into_iter().map(Some).collect() }
fn app<A, B>(f: fn(A) -> B, a: A) -> B { f(a) }
fn main() {
    println!("{:?}", Some(3).map(V::I));
    let v: Vec<Option<u8>> = vec![1u8, 2].into_iter().map(Some).collect(); println!("{:?}", v);
    let w: Vec<W> = vec![1, 2].into_iter().map(W).collect(); println!("{:?} {:?}", w, V::N);
    println!("{:?}", wrap(vec![String::from("a")]));
    let p = V::P; println!("{:?}", p(1, 'x'));
    let g: fn(char, u8) -> G<char> = G; println!("{:?}", g('c', 9));
    println!("{:?} {:?}", app(W, 5), app(Sw, "s"));
}
