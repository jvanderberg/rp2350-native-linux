//@ milestone: M2
// A xorshift generator, a histogram, mean and variance in f64.
struct Rng {
    state: u64,
}

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn main() {
    let mut rng = Rng { state: 88172645463325252 };
    let mut hist = [0u32; 10];
    for _ in 0..10000 {
        let v = rng.below(10) as usize;
        hist[v] += 1;
    }
    for i in 0..10 {
        let bar = hist[i] / 50;
        print!("{} {:5} ", i, hist[i]);
        for _ in 0..bar {
            print!("*");
        }
        println!();
    }
    let n = 5000;
    let mut sum = 0.0;
    let mut sq = 0.0;
    for _ in 0..n {
        let u = rng.unit();
        sum += u;
        sq += u * u;
    }
    let mean = sum / n as f64;
    let var = sq / n as f64 - mean * mean;
    println!("mean {:.4} variance {:.4}", mean, var);
    println!("raw {} {}", mean, var);
    println!("next {}", rng.next());
}
