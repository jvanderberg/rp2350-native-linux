//@ rank: 3
//@ item: trait Container<T> with two impls
//@ src: RBE 16.3
trait Converter<T> { fn convert(&self) -> T; }
struct Num(i32);
impl Converter<String> for Num { fn convert(&self) -> String { format!("#{}", self.0) } }
impl Converter<f64> for Num { fn convert(&self) -> f64 { self.0 as f64 / 2.0 } }
fn main() {
    let n = Num(5);
    let s: String = n.convert();
    let f: f64 = n.convert();
    println!("{s} {f}");
}
