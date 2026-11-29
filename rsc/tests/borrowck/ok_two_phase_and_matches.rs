//@ milestone: M6
//@ expect: accept
// Two-phase borrows (`v.push(v.len())` and friends), index-to-index
// assignment, matches on `&mut` enums with bindings mutated in the arms,
// and `ref mut` patterns in loops.

enum Shape { Circle { r: i32 }, Rect { w: i32, h: i32 }, Empty }

struct Pool { items: Vec<i32>, cap: usize }

impl Pool {
    fn add(&mut self, x: i32) { self.items.push(x); }
    fn len(&self) -> usize { self.items.len() }
}

fn two_phase(v: &mut Vec<usize>, p: &mut Pool) {
    v.push(v.len());
    v.insert(0, v[0]);
    let n = v.len();
    v.truncate(n - 1);
    v.extend_from_slice(&[v.len()]);
    p.add(p.len() as i32);
    p.items.push(p.cap as i32);
    p.items.push(p.items.len() as i32);
}

fn index_assign(v: &mut Vec<i32>, m: &mut [[i32; 3]; 3]) {
    for i in 1..v.len() {
        v[i] = v[i - 1] + v[i];
    }
    let n = v.len();
    v.swap(0, n - 1);
    m[0][1] = m[1][0];
    m[2][2] += m[0][0];
}

fn grow(shapes: &mut Vec<Shape>) -> i32 {
    let mut area = 0;
    for s in shapes.iter_mut() {
        match s {
            Shape::Circle { r } => {
                *r += 1;
                area += 3 * *r * *r;
            }
            Shape::Rect { w, h } => {
                *w *= 2;
                let hh = &mut *h;
                *hh += 1;
                area += *w * *h;
            }
            Shape::Empty => {}
        }
    }
    shapes.push(Shape::Empty);
    area
}

fn replace(s: &mut Shape) -> i32 {
    match s {
        Shape::Empty => {
            *s = Shape::Circle { r: 1 };
            0
        }
        Shape::Circle { r } if *r > 10 => {
            let old = *r;
            *s = Shape::Empty;
            old
        }
        Shape::Circle { r } => *r,
        Shape::Rect { w, .. } => *w,
    }
}

fn ref_mut_loop(pairs: &mut Vec<(i32, String)>) {
    for (ref mut n, ref s) in pairs.iter_mut() {
        *n += s.len() as i32;
    }
    for p in pairs.iter_mut() {
        let (ref mut n, ref mut s) = *p;
        s.push('x');
        *n += 1;
    }
    let mut i = 0;
    while i < pairs.len() {
        if let (ref mut n, _) = pairs[i] {
            *n -= 1;
        }
        i += 1;
    }
    pairs.push((0, String::new()));
}

fn option_slots(slots: &mut Vec<Option<i32>>) -> i32 {
    let mut t = 0;
    for s in slots.iter_mut() {
        if let Some(x) = s {
            *x += 1;
            t += *x;
        } else {
            *s = Some(0);
        }
    }
    if let Some(Some(x)) = slots.last_mut() {
        *x += t;
    }
    slots.push(None);
    t
}

fn main() {
    let mut v = vec![1usize];
    let mut p = Pool { items: vec![], cap: 4 };
    two_phase(&mut v, &mut p);
    let mut w = vec![1, 2, 3];
    let mut m = [[1; 3]; 3];
    index_assign(&mut w, &mut m);
    let mut sh = vec![Shape::Circle { r: 1 }, Shape::Rect { w: 1, h: 2 }];
    println!("{}", grow(&mut sh));
    println!("{}", replace(&mut sh[0]));
    let mut pr = vec![(1, String::from("a"))];
    ref_mut_loop(&mut pr);
    let mut sl = vec![Some(1), None];
    println!("{} {:?} {:?} {}", option_slots(&mut sl), v, w, pr.len());
}
