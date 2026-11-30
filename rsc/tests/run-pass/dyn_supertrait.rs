//@ milestone: M6
// 3.4.12: a supertrait's methods through the sub-trait's dyn (the vtable
// holds the supertraits' slots first), two levels deep.
trait Named { fn name(&self) -> &'static str; }
trait Animal: Named { fn legs(&self) -> u32; }
trait Pet: Animal { fn owner(&self) -> String; fn tag(&self) -> String { format!("{} ({} legs) of {}", self.name(), self.legs(), self.owner()) } }
struct Dog;
struct Bird(String);
impl Named for Dog { fn name(&self) -> &'static str { "dog" } }
impl Animal for Dog { fn legs(&self) -> u32 { 4 } }
impl Pet for Dog { fn owner(&self) -> String { String::from("ann") } }
impl Named for Bird { fn name(&self) -> &'static str { "bird" } }
impl Animal for Bird { fn legs(&self) -> u32 { 2 } }
impl Pet for Bird { fn owner(&self) -> String { self.0.clone() } }
fn describe(p: &dyn Pet) -> String { format!("{}/{}/{}", p.name(), p.legs(), p.owner()) }
fn legs(a: &dyn Animal) -> u32 { a.legs() }
fn main() {
    let pets: Vec<Box<dyn Pet>> = vec![Box::new(Dog), Box::new(Bird(String::from("bo")))];
    for p in &pets {
        println!("{} | {}", describe(&**p), p.tag());
    }
    println!("{}", legs(&Dog) + legs(&Bird(String::new())));
}
