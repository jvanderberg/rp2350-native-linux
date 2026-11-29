//@ milestone: M6
//@ std-lite: oracle-only
// The closure adapters and consumers (map, filter, filter_map, take_while,
// skip_while, flat_map, fold, for_each, any, all, find, position,
// max_by_key, min_by_key), with closures that print, so the output shows
// which items each one is asked about, and when: laziness and call order.

struct Src {
    v: Vec<i32>,
    i: usize,
    j: usize,
}

fn src(v: &[i32]) -> Src {
    Src { v: v.to_vec(), i: 0, j: v.len() }
}

impl Iterator for Src {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.i < self.j {
            self.i += 1;
            print!("n{} ", self.v[self.i - 1]);
            Some(self.v[self.i - 1])
        } else {
            print!("n- ");
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.j - self.i, Some(self.j - self.i))
    }
}

impl DoubleEndedIterator for Src {
    fn next_back(&mut self) -> Option<i32> {
        if self.i < self.j {
            self.j -= 1;
            print!("b{} ", self.v[self.j]);
            Some(self.v[self.j])
        } else {
            print!("b- ");
            None
        }
    }
}

impl ExactSizeIterator for Src {}

fn show<I: Iterator<Item = i32>>(name: &str, it: I) {
    let mut it = it;
    print!("{}: ", name);
    loop {
        match it.next() {
            Some(x) => print!("={} ", x),
            None => break,
        }
    }
    println!();
}

fn main() {
    let d = [3, 1, 4, 1, 5, 9, 2, 6];
    let k = 10;

    let mut m = src(&d).map(|x| {
        print!("m{} ", x);
        x * k
    });
    println!("map made");
    print!("nth(2): {:?} ", m.nth(2));
    print!("back: {:?} ", m.next_back());
    println!("len {}", m.len());
    show("map rev", m.rev());

    show("filter", src(&d).filter(|x| {
        print!("p{} ", x);
        *x % 2 == 1
    }));
    let mut f = src(&d).filter(|x| *x > 4);
    println!("filter back {:?} {:?}", f.next_back(), f.size_hint());
    show("filter_map", src(&d).filter_map(|x| {
        print!("f{} ", x);
        if x > 3 { Some(x - 3) } else { None }
    }));
    let mut tw = src(&d).take_while(|x| {
        print!("t{} ", x);
        *x < 5
    });
    show("take_while", tw.by_ref());
    println!("after: {:?} {:?}", tw.next(), tw.size_hint());
    show("skip_while", src(&d).skip_while(|x| {
        print!("s{} ", x);
        *x != 1
    }));
    show("flat_map", src(&[2, 0, 3]).flat_map(|n| {
        print!("i{} ", n);
        src(&d[..n as usize])
    }));
    let mut fm = src(&[1, 2, 3]).flat_map(|n| src(&d[..n as usize]));
    print!("flat_map both ends: {:?} ", fm.next());
    print!("{:?} ", fm.next_back());
    print!("{:?} ", fm.next_back());
    println!("{:?}", fm.size_hint());
    show("flat_map rest", fm);

    let s = src(&d).fold(0, |acc, x| {
        print!("a{} ", x);
        acc * 2 + x
    });
    println!("fold {}", s);
    let mut total = 0;
    src(&d).for_each(|x| total += x);
    println!("for_each {}", total);
    let mut it = src(&d);
    print!("any {} ", it.any(|x| x == 4));
    println!("then {:?}", it.next());
    print!("all {} ", it.all(|x| x < 9));
    println!("then {:?}", it.next());
    let mut it = src(&d);
    print!("find {:?} ", it.find(|x| *x > 4));
    println!("position {:?}", it.position(|x| x == 2));
    print!("max_by_key {:?} ", src(&d).max_by_key(|x| {
        print!("k{} ", x);
        *x % 3
    }));
    println!("min_by_key {:?}", src(&d).min_by_key(|x| *x % 3));
    let e: [i32; 0] = [];
    println!("empty: {:?} {:?} {} {}", src(&e).max_by_key(|x| *x), src(&e).map(|x| x + 1).next(), src(&e).any(|_| true), src(&e).all(|_| false));

    // collect after the adapters
    let v: Vec<i32> = d.iter().map(|x| x * 2).filter(|x| *x > 4).collect();
    println!("{:?} {}", v, v.len());
    let w: Vec<(usize, &i32)> = d.iter().enumerate().filter(|p| p.0 % 3 == 0).collect();
    println!("{:?}", w);
    let words = vec!["apple", "fig", "banana"];
    let lens: Vec<usize> = words.iter().map(|w| w.len()).collect();
    println!("{:?} longest {:?}", lens, words.iter().max_by_key(|w| w.len()));
}
