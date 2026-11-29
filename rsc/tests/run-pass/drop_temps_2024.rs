//@ milestone: M5
//@ edition: 2024
// Edition 2024: a block tail's temporaries drop before the block's
// locals, and an if-let scrutinee's before the else branch.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

impl D {
    fn get(&self) -> u32 {
        self.0
    }
    fn opt(&self) -> Option<u32> {
        if self.0 % 2 == 0 {
            Some(self.0)
        } else {
            None
        }
    }
}

fn mk(n: u32) -> D {
    println!("mk {}", n);
    D(n)
}

fn tail(n: u32) -> u32 {
    let _l = mk(n);
    mk(n + 1).get()
}

fn main() {
    println!("-- tails");
    println!("tail {}", tail(50));
    let v = {
        let _x = mk(60);
        mk(61).get()
    };
    println!("block {}", v);
    println!("-- if let");
    if let Some(v) = mk(30).opt() {
        println!("then {}", v);
    } else {
        println!("else");
    }
    if let Some(v) = mk(31).opt() {
        println!("then {}", v);
    } else {
        println!("else");
    }
    println!("-- while let");
    let mut i = 70;
    while let Some(v) = mk(i).opt() {
        println!("loop {}", v);
        i += 2;
        if i > 74 {
            i += 1;
        }
    }
    println!("-- end");
}
