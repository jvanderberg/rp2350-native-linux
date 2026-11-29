// From tests/run-pass/big_rng_stats.rs: u64 xorshift, a histogram, f64
// statistics; 200,000 and 50,000 draws.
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
    for _ in 0..200000 {
        let v = rng.below(10) as usize;
        hist[v] += 1;
    }
    let mut h: u32 = 0;
    for i in 0..10 {
        h = h * 3 + hist[i] % 1000;
    }
    let n = 50000;
    let mut sum = 0.0;
    let mut sq = 0.0;
    for _ in 0..n {
        let u = rng.unit();
        sum += u;
        sq += u * u;
    }
    let mean = sum / n as f64;
    let var = sq / n as f64 - mean * mean;
    println!("rng: hist {} {} {} mean {:.6} variance {:.6} next {}", hist[0], hist[9], h, mean, var, rng.next());
}
