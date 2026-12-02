//@ milestone: M5
// A `let`'s extending borrow of a place rooted in a temporary: rustc's
// `ET = *ET | ET[..] | ET.f | (ET) | rvalue` (record_subexpr_extended_temp_scopes):
// the temporary lives to the end of the block. Edition 2021.

struct D(u32);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct S {
    a: D,
    b: u32,
}

fn id(d: &D) -> u32 {
    d.0
}

// rustc_borrowck_array_disjoint_borrows_issue_135671's shape
fn swap_in_slice() {
    let slice = &mut [(0, 1)][..];
    std::mem::swap(&mut slice[0].0, &mut slice[0].1);
    println!("swap {} {}", slice[0].0, slice[0].1);
}

// `&TEMP[..]`, `&TEMP[a..b]`, `&TEMP[i]`: the array lives to the block's end
fn indexes() {
    {
        let s = &mut [D(1), D(2)][..];
        s[0].0 += 10;
        println!("slice {} {}", s[0].0, s.len());
        let t = &[D(3), D(4), D(5)][1..2];
        println!("range {}", t[0].0);
        let x = &[D(6), D(7)][1];
        println!("index {}", x.0);
        println!("block end");
    }
    println!("after block");
}

// `&TEMP.f` and a nested tuple field
fn fields() {
    {
        let f = &S { a: D(20), b: 7 }.a;
        println!("field {}", f.0);
        let t = &((D(21), 1), D(22)).0 .0;
        println!("tuple {}", t.0);
        let m = &mut (D(23), 5).1;
        *m += 1;
        println!("mut field {}", m);
        let b = &S { a: D(24), b: 8 }.b;
        println!("copy field {}", b);
        println!("block end");
    }
    println!("after block");
}

// not extended: no borrow, a borrow passed to a call, and the index
// expression's own temporaries
fn not_extended() {
    {
        let n = [D(30)][0].0;
        println!("value {}", n);
        let k = id(&[D(31)][0]);
        println!("call {}", k);
        let v = [1u32, 2];
        let e = &v[(id(&D(32)) - 32) as usize];
        println!("index operand {}", e);
        let w = [D(33), D(34)];
        let r = &w[(id(&D(35)) - 35) as usize..1];
        println!("range operand {}", r.len());
        println!("block end");
    }
    println!("after block");
}

// through a block tail and an if, as `let`'s other extending forms
fn nested_forms(c: bool) {
    {
        let x = { &[D(40), D(41)][1] };
        let y = if c { &(D(42), 0).0 } else { &(D(43), 0).0 };
        println!("forms {} {}", x.0, y.0);
        println!("block end");
    }
    println!("after block");
}

fn main() {
    swap_in_slice();
    indexes();
    fields();
    not_extended();
    nested_forms(true);
    nested_forms(false);
}
