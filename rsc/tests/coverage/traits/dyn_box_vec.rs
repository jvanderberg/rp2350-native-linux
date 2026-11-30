//@ rank: 2
//@ item: Vec<Box<dyn Shape>>
//@ src: Book 17.2
trait Draw { fn draw(&self) -> String; }
struct Button { label: String }
struct SelectBox { options: Vec<String> }
impl Draw for Button { fn draw(&self) -> String { format!("[{}]", self.label) } }
impl Draw for SelectBox { fn draw(&self) -> String { format!("<{}>", self.options.join("|")) } }
struct Screen { components: Vec<Box<dyn Draw>> }
impl Screen {
    fn run(&self) { for c in self.components.iter() { println!("{}", c.draw()); } }
}
fn main() {
    let screen = Screen { components: vec![
        Box::new(SelectBox { options: vec!["Yes".into(), "No".into()] }),
        Box::new(Button { label: "OK".into() }),
    ] };
    screen.run();
}
