//@ milestone: M5
// Vec's == and != compare element by element through the elements' `ne`
// (as rustc's), stopping at the first difference.
struct W(i32);
impl PartialEq for W {
    fn eq(&self, o: &W) -> bool {
        println!("eq {} {}", self.0, o.0);
        self.0 == o.0
    }
    fn ne(&self, o: &W) -> bool {
        println!("ne {} {}", self.0, o.0);
        self.0 != o.0
    }
}
fn main() {
    let a = vec![W(1), W(2), W(5)];
    let b = vec![W(1), W(3), W(5)];
    let c = vec![W(1)];
    println!("== {}", a == b);
    println!("!= {}", a != b);
    println!("len {}", a == c);
    println!("same {}", a == a);
    let e: Vec<W> = Vec::new();
    println!("empty {}", e == Vec::new());
}
