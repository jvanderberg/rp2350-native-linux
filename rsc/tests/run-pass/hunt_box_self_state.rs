//@ milestone: M6
// B-hunt (G150): a Box<dyn State> machine through self: Box<Self> receivers, reassigned in a loop over borrowed words
trait State { fn next(self: Box<Self>, input: &str) -> Box<dyn State>; fn name(&self) -> String; }
struct Idle; struct Run { steps: Vec<String> }
impl State for Idle {
    fn next(self: Box<Self>, input: &str) -> Box<dyn State> { if input == "go" { Box::new(Run { steps: vec![] }) } else { self } }
    fn name(&self) -> String { "idle".into() }
}
impl State for Run {
    fn next(mut self: Box<Self>, input: &str) -> Box<dyn State> {
        if input == "stop" { return Box::new(Idle); }
        self.steps.push(input.to_string());
        self
    }
    fn name(&self) -> String { format!("run{}", self.steps.len()) }
}
fn main() {
    let mut s: Box<dyn State> = Box::new(Idle);
    let inputs = String::from("x go a b stop go c");
    for w in inputs.split(' ') {
        s = s.next(w);
        let n = s.name();
        println!("{} {}", w, n);
    }
}
