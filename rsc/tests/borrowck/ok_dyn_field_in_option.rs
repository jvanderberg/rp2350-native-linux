//@ milestone: M6
//@ expect: accept
//@ known: S: G127: the drop glue's signature (rt.rs fresh_regions) gives a `dyn` outside a `&` `'static`, so a struct's `Option<Box<dyn Tr + 'a>>` field is E0521 at its drop
// A `Box<dyn FnMut + 'a>` inside an Option, a Vec or a tuple in a struct
// with a lifetime: an event's handlers, registered, fired, dropped.
struct Ev<'a> {
    handlers: Vec<Box<dyn FnMut(i32) + 'a>>,
    last: Option<Box<dyn Fn() -> i32 + 'a>>,
}

impl<'a> Ev<'a> {
    fn add(&mut self, f: Box<dyn FnMut(i32) + 'a>) {
        self.handlers.push(f);
    }
    fn fire(&mut self, x: i32) {
        for h in self.handlers.iter_mut() {
            h(x);
        }
    }
}

fn main() {
    let mut log = Vec::new();
    let k = 7;
    {
        let mut ev = Ev { handlers: Vec::new(), last: None };
        ev.add(Box::new(|x| log.push(x)));
        ev.last = Some(Box::new(|| k));
        ev.fire(1);
        ev.fire(2);
        if let Some(f) = &ev.last {
            println!("{}", f());
        }
    }
    println!("{:?}", log);
}
