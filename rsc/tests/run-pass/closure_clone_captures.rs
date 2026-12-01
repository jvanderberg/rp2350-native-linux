//@ milestone: M6
// G217: a closure is Clone when its captures are (rustc's), not only
// Copy: moved Strings, a Vec, a derive(Clone) struct, a shared borrow;
// the clone is its own (the original dropped first), in a Clone bound.
#[derive(Clone, Debug)]
struct P { name: String, n: u32 }

fn twice<F: Fn() -> String + Clone>(f: F) -> String {
    let g = f.clone();
    f() + &g()
}

fn main() {
    let v = vec![1usize, 2, 3];
    let s = String::from("ab");
    let it = v.iter().map(move |x| x + s.len());
    let c = it.clone();
    println!("{} {}", c.sum::<usize>(), it.count());
    let p = P { name: String::from("p"), n: 7 };
    let w = vec![String::from("x"), String::from("yz")];
    let f = move || format!("{}{}{:?}", p.name, p.n, w);
    let g = f.clone();
    drop(f);
    println!("{}", g());
    let t = String::from("t");
    let u = String::from("uu");
    let r = &u;
    let h = move || r.len() + t.len();
    println!("{}", twice(move || String::from("q")) + &h.clone()().to_string());
}
