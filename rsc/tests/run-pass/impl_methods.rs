//@ milestone: M2
struct Counter {
    count: u32,
    step: u32,
}

impl Counter {
    fn new(step: u32) -> Counter {
        Counter { count: 0, step }
    }

    fn with_start(start: u32) -> Self {
        Self { count: start, step: 1 }
    }

    fn tick(&mut self) -> u32 {
        self.count += self.step;
        self.count
    }

    fn get(&self) -> u32 {
        self.count
    }

    fn is_past(&self, n: u32) -> bool {
        self.get() > n
    }

    fn into_total(self) -> u32 {
        self.count * 1000 + self.step
    }
}

struct Vec2 {
    x: f64,
    y: f64,
}

impl Vec2 {
    fn add(&self, o: &Vec2) -> Vec2 {
        Vec2 { x: self.x + o.x, y: self.y + o.y }
    }
    fn dot(&self, o: &Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }
}

fn main() {
    let mut c = Counter::new(3);
    c.tick();
    c.tick();
    println!("{} {}", c.get(), c.is_past(5));
    let mut d = Counter::with_start(10);
    let t = d.tick();
    println!("{} {}", t, d.into_total());
    let a = Vec2 { x: 1.5, y: 2.0 };
    let b = Vec2 { x: -0.5, y: 4.0 };
    let s = a.add(&b);
    println!("{} {} {}", s.x, s.y, a.dot(&b));
    println!("{}", c.into_total());
}
