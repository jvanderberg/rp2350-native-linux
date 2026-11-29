//@ milestone: M6
//@ expect: accept
// `for` over iterator adapters, closures in the loop body, disjoint
// fields of `self` across the loop, and `while let` over `next`/`pop`.

struct Bag { items: Vec<i32>, count: usize, log: Vec<String> }

impl Bag {
    fn tally(&mut self) {
        for x in self.items.iter() {
            self.count += 1;
            if *x > 0 {
                self.log.push(x.to_string());
            }
        }
        for x in self.items.iter_mut() {
            *x += self.count as i32;
        }
    }
    fn biggest(&self) -> Option<&i32> {
        let mut best: Option<&i32> = None;
        for x in &self.items {
            match best {
                Some(b) if *b >= *x => {}
                _ => best = Some(x),
            }
        }
        best
    }
}

fn adapters(v: &mut Vec<i32>) -> i32 {
    // (item types annotated: sema doesn't yet normalize an adapter's
    // `type Item = I::Item`)
    let mut t = 0;
    for (i, x) in v.iter().enumerate() {
        let x: &i32 = x;
        t += i as i32 * *x;
    }
    for x in v.iter().rev() {
        let x: &i32 = x;
        t -= *x;
    }
    for (i, x) in v.iter_mut().enumerate() {
        let x: &mut i32 = x;
        *x += i as i32;
    }
    v.push(t);
    t
}

fn closures_in_body(v: &mut Vec<i32>) -> i32 {
    let mut sum = 0;
    for x in v.iter_mut() {
        let mut bump = |d: i32| *x += d;
        bump(1);
        bump(2);
        let read = || *x * 2;
        sum += read();
    }
    let k = 3;
    for x in v.iter() {
        let f = |y: i32| y + k + *x;
        sum += f(1);
    }
    v.retain(|x| *x != sum);
    sum
}

fn strings(words: &[String]) -> usize {
    let mut n = 0;
    for w in words {
        n += w.len();
        let r: &String = w;
        for x in words.iter() {
            n += x.len() + r.len();
        }
    }
    n
}

fn while_lets(mut v: Vec<String>) -> usize {
    let mut n = 0;
    let mut it = v.iter();
    while let Some(s) = it.next() {
        n += s.len();
    }
    v.push(String::from("x"));
    while let Some(s) = v.pop() {
        n += s.len();
        if n > 100 {
            break;
        }
    }
    v.clear();
    n
}

fn into_iter_after_borrow(v: Vec<String>) -> Vec<String> {
    let n = { let r = &v; r.len() };
    let mut out = Vec::new();
    for s in v.into_iter() {
        if s.len() < n + 5 {
            out.push(s);
        }
    }
    out
}

fn main() {
    let mut b = Bag { items: vec![1, -2, 3], count: 0, log: Vec::new() };
    b.tally();
    println!("{:?} {}", b.biggest(), b.count);
    let mut v = vec![1, 2, 3];
    println!("{}", adapters(&mut v));
    println!("{}", closures_in_body(&mut v));
    let w = vec![String::from("abc"), String::from("a")];
    println!("{}", strings(&w));
    println!("{}", into_iter_after_borrow(w.clone()).len());
    println!("{}", while_lets(w));
}
