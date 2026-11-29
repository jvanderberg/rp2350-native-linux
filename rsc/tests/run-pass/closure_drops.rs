//@ milestone: M6
// The drop order of closure environments: by-value captures drop with the
// closure (in capture order), an FnOnce body drops what it didn't move,
// and the FnOnce shim of an Fn closure drops it after the call.

struct D(&'static str);

impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn call_once<F: FnOnce() -> i32>(f: F) -> i32 {
    f()
}

fn call<F: Fn() -> usize>(f: F) -> usize {
    f() + f()
}

fn main() {
    {
        let a = D("a");
        let b = D("b");
        let c = move || {
            println!("{} {}", b.0, a.0);
        };
        c();
        println!("end of block");
    }
    {
        let x = D("x");
        let y = D("y");
        let f = move || {
            drop(y);
            7
        };
        println!("{}", call_once(f));
        println!("after call_once");
        let _keep = x;
    }
    {
        let z = D("z");
        let g = move || z.0.len();
        println!("{}", call(&g));
        println!("{}", call_once(move || g() as i32));
        println!("after shim");
    }
    {
        let v = D("v");
        let r = &v;
        let h = || r.0.len();
        println!("{}", h());
    }
    println!("done");
}
