// From tests/run-pass/big_matrix.rs: 3x3 f64 product, determinant and
// inverse, 2000 rounds.
struct M3 {
    m: [[f64; 3]; 3],
}

impl M3 {
    fn identity() -> M3 {
        let mut m = [[0.0; 3]; 3];
        for i in 0..3 {
            m[i][i] = 1.0;
        }
        M3 { m }
    }

    fn mul(&self, o: &M3) -> M3 {
        let mut r = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                let mut s = 0.0;
                for k in 0..3 {
                    s += self.m[i][k] * o.m[k][j];
                }
                r[i][j] = s;
            }
        }
        M3 { m: r }
    }

    fn det(&self) -> f64 {
        let m = &self.m;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    fn inverse(&self) -> Option<M3> {
        let d = self.det();
        if d == 0.0 {
            return None;
        }
        let m = &self.m;
        let mut r = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                let (a, b) = ((j + 1) % 3, (j + 2) % 3);
                let (c, e) = ((i + 1) % 3, (i + 2) % 3);
                r[i][j] = (m[a][c] * m[b][e] - m[a][e] * m[b][c]) / d;
            }
        }
        Some(M3 { m: r })
    }

    fn max_diff(&self, o: &M3) -> f64 {
        let mut d = 0.0;
        for i in 0..3 {
            for j in 0..3 {
                let x = self.m[i][j] - o.m[i][j];
                let x = if x < 0.0 { -x } else { x };
                if x > d {
                    d = x;
                }
            }
        }
        d
    }
}

fn main() {
    let a = M3 { m: [[2.0, -1.0, 0.0], [-1.0, 2.0, -1.0], [0.0, -1.0, 2.0]] };
    let mut x = M3 { m: [[1.0, 2.0, 3.0], [0.0, 1.0, 4.0], [5.0, 6.0, 0.0]] };
    let mut acc = 0.0;
    let mut worst = 0.0;
    for k in 0..2000 {
        let p = a.mul(&x);
        acc += p.det() / 1000.0;
        match p.inverse() {
            Some(inv) => {
                let e = inv.mul(&p).max_diff(&M3::identity());
                if e > worst {
                    worst = e;
                }
            }
            None => acc += 1.0,
        }
        x.m[k % 3][(k / 3) % 3] += 0.5;
    }
    println!("matrix: {:.6} worst {:.3e}", acc, worst);
}
