//@ milestone: M3
//@ expect: accept
// Stress: about 1,000 lines, many functions with borrows, moves, structs,
// loops and matches, plus one long function (generated; every one valid).

struct Acc {
    sum: i64,
    count: u32,
    last: i32,
}

struct Tok {
    id: u32,
    val: i32,
}

enum Op {
    Add(i32),
    Mul(i32),
    Keep(Tok),
    Nop,
}

impl Acc {
    fn push(&mut self, v: i32) {
        self.sum += v as i64;
        self.count += 1;
        self.last = v;
    }
    fn last(&self) -> i32 {
        self.last
    }
    fn last_mut(&mut self) -> &mut i32 {
        &mut self.last
    }
}

fn f0(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 3 + 0) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f1(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(1)
        } else if j == 1 {
            Op::Mul(2)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 1;
    out
}

fn f2(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 2;
        x = *v;
    } else {
        *o = Some(2);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f3(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 3);
            words += 1;
        }
    }
    words
}

fn f4(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 7 + 4) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f5(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(5)
        } else if j == 1 {
            Op::Mul(1)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 5;
    out
}

fn f6(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 6;
        x = *v;
    } else {
        *o = Some(6);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f7(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 7);
            words += 1;
        }
    }
    words
}

fn f8(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 11 + 8) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f9(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(9)
        } else if j == 1 {
            Op::Mul(5)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 9;
    out
}

fn f10(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 10;
        x = *v;
    } else {
        *o = Some(10);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f11(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 11);
            words += 1;
        }
    }
    words
}

fn f12(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 15 + 12) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f13(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(13)
        } else if j == 1 {
            Op::Mul(4)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 13;
    out
}

fn f14(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 14;
        x = *v;
    } else {
        *o = Some(14);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f15(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 15);
            words += 1;
        }
    }
    words
}

fn f16(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 19 + 16) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f17(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(17)
        } else if j == 1 {
            Op::Mul(3)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 17;
    out
}

fn f18(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 18;
        x = *v;
    } else {
        *o = Some(18);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f19(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 19);
            words += 1;
        }
    }
    words
}

fn f20(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 23 + 20) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f21(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(21)
        } else if j == 1 {
            Op::Mul(2)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 21;
    out
}

fn f22(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 22;
        x = *v;
    } else {
        *o = Some(22);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f23(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 23);
            words += 1;
        }
    }
    words
}

fn f24(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 27 + 24) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f25(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(25)
        } else if j == 1 {
            Op::Mul(1)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 25;
    out
}

fn f26(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 26;
        x = *v;
    } else {
        *o = Some(26);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f27(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 27);
            words += 1;
        }
    }
    words
}

fn f28(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 31 + 28) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f29(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(29)
        } else if j == 1 {
            Op::Mul(5)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 29;
    out
}

fn f30(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 30;
        x = *v;
    } else {
        *o = Some(30);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f31(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 31);
            words += 1;
        }
    }
    words
}

fn f32(a: &mut [i32; 8], acc: &mut Acc) -> i32 {
    for j in 0..8 {
        let r = &mut a[j];
        *r = (*r * 35 + 32) % 97;
        acc.push(*r);
    }
    let mut best = &a[0];
    for j in 0..8 {
        if a[j] > *best {
            best = &a[j];
        }
    }
    *acc.last_mut() += *best;
    acc.add_last()
}

fn f33(t: Tok, acc: &mut Acc) -> Tok {
    let mut held = Some(t);
    let mut out = Tok { id: 0, val: 0 };
    for j in 0..4 {
        let op = if j == 0 {
            Op::Add(33)
        } else if j == 1 {
            Op::Mul(4)
        } else if j == 2 {
            let k = held;
            held = None;
            match k {
                Some(k) => Op::Keep(k),
                None => Op::Nop,
            }
        } else {
            Op::Nop
        };
        match op {
            Op::Add(n) => acc.push(n),
            Op::Mul(n) => acc.push(acc.last() * n),
            Op::Keep(k) => out = k,
            Op::Nop => {}
        }
    }
    out.val += acc.last() % 1000;
    out.id += 33;
    out
}

fn f34(o: &mut Option<i32>, acc: &mut Acc) -> i32 {
    let x: i32;
    if let Some(v) = o {
        *v += 34;
        x = *v;
    } else {
        *o = Some(34);
        x = 0;
    }
    let r = &*o;
    let y = match r {
        Some(v) => *v,
        None => -1,
    };
    acc.push(x + y);
    x + y
}

fn f35(s: &str, acc: &mut Acc) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut words = 0;
    while i < b.len() {
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        if i > start {
            let word = &s[start..i];
            acc.push(word.len() as i32 + 35);
            words += 1;
        }
    }
    words
}

impl Acc {
    fn add_last(&mut self) -> i32 {
        self.push(self.last());
        self.last
    }
}

fn long_body(acc: &mut Acc) -> i64 {
    let mut a = [0i32; 8];
    let mut o: Option<i32> = None;
    let mut t = Tok { id: 1, val: 2 };
    let mut total: i64 = 0;
    total += f0(&mut a, acc) as i64;
    {
        let r = &a[0];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f1(t, acc);
    total += t.val as i64;
    {
        let r = &a[1];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f2(&mut o, acc) as i64;
    {
        let r = &a[2];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f3("alpha beta  gamma 3", acc) as i64;
    {
        let r = &a[3];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f4(&mut a, acc) as i64;
    {
        let r = &a[4];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f5(t, acc);
    total += t.val as i64;
    {
        let r = &a[5];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f6(&mut o, acc) as i64;
    {
        let r = &a[6];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f7("alpha beta  gamma 7", acc) as i64;
    {
        let r = &a[7];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f8(&mut a, acc) as i64;
    {
        let r = &a[0];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f9(t, acc);
    total += t.val as i64;
    {
        let r = &a[1];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f10(&mut o, acc) as i64;
    {
        let r = &a[2];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f11("alpha beta  gamma 11", acc) as i64;
    {
        let r = &a[3];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f12(&mut a, acc) as i64;
    {
        let r = &a[4];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f13(t, acc);
    total += t.val as i64;
    {
        let r = &a[5];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f14(&mut o, acc) as i64;
    {
        let r = &a[6];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f15("alpha beta  gamma 15", acc) as i64;
    {
        let r = &a[7];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f16(&mut a, acc) as i64;
    {
        let r = &a[0];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f17(t, acc);
    total += t.val as i64;
    {
        let r = &a[1];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f18(&mut o, acc) as i64;
    {
        let r = &a[2];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f19("alpha beta  gamma 19", acc) as i64;
    {
        let r = &a[3];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f20(&mut a, acc) as i64;
    {
        let r = &a[4];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f21(t, acc);
    total += t.val as i64;
    {
        let r = &a[5];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f22(&mut o, acc) as i64;
    {
        let r = &a[6];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f23("alpha beta  gamma 23", acc) as i64;
    {
        let r = &a[7];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f24(&mut a, acc) as i64;
    {
        let r = &a[0];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f25(t, acc);
    total += t.val as i64;
    {
        let r = &a[1];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f26(&mut o, acc) as i64;
    {
        let r = &a[2];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f27("alpha beta  gamma 27", acc) as i64;
    {
        let r = &a[3];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f28(&mut a, acc) as i64;
    {
        let r = &a[4];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f29(t, acc);
    total += t.val as i64;
    {
        let r = &a[5];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f30(&mut o, acc) as i64;
    {
        let r = &a[6];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f31("alpha beta  gamma 31", acc) as i64;
    {
        let r = &a[7];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f32(&mut a, acc) as i64;
    {
        let r = &a[0];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    t = f33(t, acc);
    total += t.val as i64;
    {
        let r = &a[1];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f34(&mut o, acc) as i64;
    {
        let r = &a[2];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total += f35("alpha beta  gamma 35", acc) as i64;
    {
        let r = &a[3];
        let m = acc.last_mut();
        *m += *r % 7;
    }
    total + t.id as i64 + acc.sum
}

fn main() {
    let mut acc = Acc { sum: 0, count: 0, last: 0 };
    let t = long_body(&mut acc);
    println!("{} {} {}", t, acc.count, acc.last);
}
